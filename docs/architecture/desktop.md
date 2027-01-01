# Desktop app (desktop-v0.1.0, ADR-0006, ADR-0041)

Part of the [architecture overview](../architecture.md).

The Electron app (`apps/desktop`, Electron 46.0.0-beta.7) runs the same core as the server and
loads the same web build; only the transport and the frame around the page differ.

```
Electron main process (apps/desktop/src/main)       window, `fdash:` scheme, single instance lock
  │  CoreLink (stdin, stdout) ─▶ core (fdash-server desktop, a child process)      no HTTP, no port
  │                                └─▶ workers, plugin hosts (as in the server)
  ├─ LinkRelay: a MessagePort per window ──▶ core: JSON route calls and the event protocol
  └─ LinkRelay: protocol.handle("fdash") ──▶ core: stream routes and the web build
renderer (apps/web build, sandboxed, context isolation)
  preload: forwards the window's port, exposes `window.fdashDesktop` (version, window buttons)
```

- **The core process.** `CoreProcess` (`main/core/core-process.ts`) starts the core, restarts it after exit code 75
  (plugin restart) or a crash (at most 3 quick crashes a minute, then an error box), gives every window a new
  channel and writes the core's log. A crash or a memory blow-up of the core cannot close the windows. The app
  imports nothing of the core. A packaged app runs the one in `resources/core`; in development it is
  `rust/target/debug/fdash-server` or the path in `FDASH_DESKTOP_CORE_EXECUTABLE`, which a packaged app ignores.
- **The link.** A framed pipe link (`CoreLink`, [Processes](rust-processes.md)), with an environment of a few named
  variables. Plugins in WebAssembly, all of fdash's own among them, run in processes of the core's executable (ADR-0042),
  plugins in JavaScript on the app's own Node (`pluginNode`: `resources/node` in a packaged app, in development
  `FDASH_NODE` or the Node that runs pnpm), which the app names in the link's `start` message; Electron's executable is no Node in a package
  (fuses off, `electron-builder.config.cjs`). On Linux `LD_LIBRARY_PATH` names the folder of the `libatomic` it needs, and the
  core and its workers hand it on. On Linux the core first closes
  what Electron left open in it (`close_inherited_files`): `spawn` passes on every descriptor without `CLOEXEC`. `LinkRelay` passes the windows' texts and the scheme's requests between Electron and the link; it knows
  neither Electron nor the process, so it can move out of the main process. When the core is gone it closes the windows'
  channels, which fails their pending calls. At most 64 requests of the scheme are open at once
  (`MAX_OPEN_SCHEME_REQUESTS`), more wait: each may hold 1 MiB while its page does not read. Listings in parts have
  64 places of their own, so entering a folder never waits for pictures, media or downloads. A start that another program's hold on a pipe
  prevented (`EBUSY`, Windows) is tried up to 5 times.
- **The core's side.** `run_desktop` (`rust/crates/server/src/desktop/`,
  [ADR-0041](../adr/0041-desktop-app-with-a-native-core.md)) starts the same `start_core` as the server. The app says
  over the link where things are; of the environment's `FDASH_*` variables only the log level counts. It answers
  `ready` or `failed` and ends when the app asks, when the link closes or after a signal, within 10
  seconds. `AppServer` has a `Window` task per window: JSON route calls side by side and the event protocol, through
  the same `CoreApi` as HTTP. A text longer than a message may be goes as a stream. The event connection of a page that lets
  more than 8 MiB wait is closed, as over a WebSocket. A window's text over 32 MiB and 64 KiB is refused, not gathered.
- **Logs.** The core's stdout and stderr are piped (a packaged app on Windows has no console)
  into `<userData>/logs/fdash.log` (`app.setAppLogsPath`), together with the main process's own
  entries and its uncaught errors, one JSON object per line in the shape of the server's
  (`main/logging/`: `RotatingLogFile` rotates at 5 MiB and keeps 3 older files, `DesktopLog` keeps
  the core's JSON lines as they are and wraps other output). Every unexpected exit is logged with
  its exit code (NTSTATUS codes in hexadecimal) and the core's latest error lines; the failure
  dialog shows those lines and the log file's path and offers to open the log folder.
- **Window channel.** The main process creates a `MessageChannelMain` per window, keeps one end
  for `LinkRelay` and gives the other to the page (through the preload, as a
  window message). Messages are JSON text, never structured clones of large objects
  (`DesktopClientMessageSchema`, `DesktopCoreMessageSchema` in `contracts/src/ipc`): a `call`
  carries a route name and its request (params, query, body, revision, idempotency key) to
  the core API's handler of that name and gets the outcome and the versions back; `events.*` carry the
  WebSocket protocol's text messages per connection. Stream routes are refused on the channel.
- **`fdash:` scheme.** A privileged standard, secure scheme with fetch, CORS and streaming. Bodies
  move as binary streams of the link in pieces of at most 256 KiB, each with a credit of its own, so
  neither side buffers a whole file. The core (`scheme.rs`) serves the stream routes of the API (content with
  `Range`, capability content, renditions, plugin assets, downloads, uploads, plugin installs) through the same
  `CoreApi::stream` as HTTP, and the web build with an SPA fallback; JSON routes are not served there. Mutating
  requests need the CSRF header and, when an `Origin` is sent, `fdash://app`. An answer that the page no longer
  wants ends the work behind it at once, also a download's job that has not sent its first bytes. Plugin pages
  keep their CSP sandbox (opaque origin).
- **Web side.** `appEnvironment()` (`apps/web/src/infrastructure/app-environment.ts`) picks the
  desktop adapters when the preload's bridge is present: `createHttpCoreClient` with a
  `PortRouteTransport` (the route calls over the channel) instead of `HttpRouteTransport`, the same
  `BrowserEventStream` over a port socket, `desktopPlatform` (browser services plus
  `desktopVersion` and `followTheme`), and no service worker. URLs (`contentUrl` and friends) stay
  relative, so they resolve to `fdash://app/...`. Components do not know which one runs.
- **Window.** `titleBarStyle: "hidden"` with `titleBarOverlay` (the ADR-0028 header as in the PWA,
  its bottom line just below the overlay);
  `Platform.followTheme` reads the header's colours on the UI root when its theme attribute or the
  OS scheme changes and the main process applies them with `setTitleBarOverlay`. The app menu is
  removed; links to `http(s)` open in the system browser, navigation away from `fdash://app` is
  blocked.
- **The system's programs (ADR-0062).** `window.fdashDesktop.openItem({ path, how })` (`ipcRenderer.invoke`) is answered only for the
  main frame of `fdash://app/` and a message of `DesktopOpenItemSchema`. The main process asks the core where the item is with `item.locate`
  on the link (`desktop/locate.rs`, use case `LocateItem`, port `ItemLocator`); neither a window's channel nor the HTTP API has this.
  The way back, for paths that another program put into the clipboard, is `item.identify` on the same link (`desktop/identify.rs`, use case
  `IdentifyItems`, `ItemLocator::item_at`): for each path an item, or why none (in no root, gone, denied, unsupported). The app does not send it yet.
  `SystemActions` (`src/main/system/`, one implementation for each system, chosen in `system-actions-of.ts`) opens, shows or starts. The app of
  the repository writes what it would ask into the file of `FDASH_DESKTOP_SYSTEM_RECORD` instead, for tests.
- **The system's clipboard (ADR-0063).** `SystemClipboard` (`src/main/system/`, chosen in `system-clipboard-of.ts`): on Windows the
  helper `fdash-clipboard.exe` (crate `fdash-clipboard`, calls in `fdash-os`), started at the first use, over its stdin and stdout
  with the frames of the process links (`contracts/src/ipc/clipboard-link.ts`); none on Linux. A packaged app has the helper beside
  the core in `resources/core`. From source there is one only when asked: `pnpm --filter @fdash-app/desktop start` builds the debug
  helper and passes `--fdash-use-clipboard` (or `FDASH_DESKTOP_CLIPBOARD_EXECUTABLE` names it); in tests a recorder stands in.
- **Files without a path of the system** (in archives). When a copy has one, the app writes no paths: it asks the helper to
  offer all of the items (`clipboard.offer`), which puts an OLE data object on the clipboard, served by a thread of its own
  (`fdash-os`, `offer_thread.rs`). When a program pastes, the helper asks for the list (`clipboard.list`) and for each
  file's bytes (`clipboard.open`), which come as streams of the link with the credit of its frames. The main process answers
  from the core's API as any client: `GET /fs/list/parts` folder by folder and `GET /fs/content` with a range
  (`offered-files.ts`, `helper-serving.ts`), so nothing asks what a path is in. A core started anew refuses them; a cut of
  such items is kept for fdash alone.
- **Who asks for it.** Where there is a clipboard, the preload has `clipboard` in the bridge, and the page's platform
  `clipboardFiles`, which makes `ClipboardActions` the computer's instead of the core's drafts
  (`apps/web/src/features/clipboard/`). The page sends and gets `VfsPath` only (`contracts/src/ipc/desktop-clipboard.ts`); the
  main process (`clipboard-files.ts`) checks `isAppFrame`, translates with `item.locate` and `item.identify`, writes the paths
  without `\\?\` where the short form holds them, and answers one question after another. A paste is a transfer plan and job like a
  drop; a cut is not given twice while it is pasted, and the clipboard is emptied only after the core took the job.
- **Permissions.** `installPermissionPolicy` (`src/main/permissions.ts`) installs request and
  check handlers on the default session that grant only what the app uses
  (`GRANTED_PERMISSIONS` in `permission-policy.ts`: `clipboard-sanitized-write` for copying a
  path, asked by the main frame of `fdash://app/`), deny every other permission, every device
  (HID, serial, USB) and every `<webview>`. Electron would grant them by default.
- **Data.** `userData` is `<appData>/fdash` (or `--fdash-data-dir=<folder>`); the core's state
  folder is `<userData>/core` (the server's state files and SQLite, apart from Chromium's own
  folders, whose `Cache` would clash with fdash's `cache` on case-insensitive file systems). The
  server's configuration file `<userData>/core/fdash.toml` is read when the user made one; the app writes none.
- **Drives (ADR-0044).** The storage (ADR-0064) is the drives of the machine, also for a server without Docker: on Windows each letter (id `c`,
  label `C:`, the volume's name apart in `volumeName`, which only lists of roots show), on Linux `/` as `filesystem` and
  each other mounted disk (`linux_disks.rs`). See [Disks that come and go](#disks-that-come-and-go). The core also
  says where the user's home folder is within them (`GET /roots`, `home`; `open_storage.rs`). A job keeps the serial numbers of the disks in its drives
  (`job_disks.rs`), and its worker refuses every call on another one (`LocalVfs::open_root`). Drives are never probed by writing. `no_error_dialogs` keeps Windows
  from asking for a disk when a drive is empty.
- **Packaging.** electron-builder (`apps/desktop/electron-builder.config.cjs`): app.asar holds only
  a bootstrap; the app, the core's executable and the built-in plugins are real files in `resources/core`, the
  runtime bundles of [Build and delivery](../architecture.md#build-and-delivery) (staged by `tooling/desktop/stage-desktop.mjs` with
  `stage-runtime.mjs --desktop`: about 300 plain files, copied the same way on every system;
  `tooling/desktop/package-desktop.mjs` runs the whole build for CI and `package:local`),
  because the permission model grants real paths. `resources/node` holds the official Node for plugins in JavaScript and its
  licence (`stage-node.mjs`, version in `.node-version`). electron-builder keeps Electron's
  `LICENSE.electron.txt` and Chromium's `LICENSES.chromium.html` next to the executable. Release flow in
  docs/releasing.md "Desktop line".
- **Tests.** Unit tests of the link and the relay against a fake core, `rust/crates/server/tests/desktop.rs` with the
  app's own `CoreProcess` and the real executable under plain Node, and an end-to-end test driving Electron
  (`e2e/electron`, `pnpm test:e2e:desktop`, docs/testing.md "Desktop app"). Measurements:
  `tooling/startup/measure-desktop.mjs`, results in docs/progress/m6-performance.md "Desktop".
- **Viewers and plugins in windows of their own** (ADR-0038) work as in a browser: [detached windows](detached-windows.md).
- **Not yet.** Auto-update, signing with a developer identity and the other Electron fuses (M6-28).

## Disks that come and go

ADR-0066. A removable disk (bus or type, `drive_kind.rs` of `fdash-os`, `/sys` on Linux) has the root id
`usb-<identity of its file system>` (`disk_identity.rs`); every other disk keeps its letter or `filesystem`.

- `Drives` (application): `places` (what can hold a disk), `present` (what is there, with its id), `beyond_places`
  (those of them the places do not tell of, the only ones the start asks), `state` (a number
  that changes when something came or went, from what the system knows already), `disk` (which disk a folder is on)
  and `absent_label`.
- `SystemDrives` asks each disk on a thread of its own, 1 s for all, and does not ask a late one again until it has
  answered. `windows_drives.rs` and `unix_drives.rs` say which places are connected.
- `LocalRootRegistry` (`known_root.rs`) remembers every root it saw. A stored path of an absent disk resolves and fails
  with `rootMissing`; a removable disk is compared by its number on every call, also in the worker.
- `Drives.watch` passes on what the system tells: `CM_Register_Notification` for volumes on Windows
  (`volume_watch.rs`), `poll` on `/proc/self/mountinfo` on Linux (`mount_watch.rs`), and a late answer of a disk.
- `RootsWatch` (application) waits for such a word, then looks at `state` at a few growing waits and publishes
  `roots.changed` at each difference; nothing runs on a schedule. The web then reads `GET /roots` again and reloads the
  listings of roots that came or went (`use-jobs.ts`). A changed card and a new network drive are not told; they
  show when the window gets the focus.
