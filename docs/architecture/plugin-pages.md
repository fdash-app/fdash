# Plugin pages and viewers (M5, layer 5)

Part of the [architecture overview](../architecture.md).

Server side (brief 8.7, 14.1 item 6):

- Page files. `GET /public/plugins/:id/:version/assets/*` (`ReadPluginAsset`) serves a file of an
  enabled plugin, of its current version only, and only below the folder of one of its declared
  pages or `assets/`, so server code and the manifest are never served; a
  page must lie in a folder of its own (`checkManifest`) and exist (`FsPluginDiscovery`). Files go
  through the `PluginAssetReader` port (`FsPluginAssetReader`: links are followed only inside the
  plugin folder). Every answer, errors included, carries `Content-Security-Policy: sandbox
  allow-scripts; default-src 'none'; script-src 'self'; ... frame-ancestors 'self'` (no inline
  scripts; a page opened directly in a tab still has an opaque origin), `nosniff`,
  `Access-Control-Allow-Origin: *` and `Cross-Origin-Resource-Policy: cross-origin` (the page's
  requests come from an opaque origin) and `Cache-Control: public, max-age=31536000, immutable`
  (the version is in the URL). The page itself is `private, no-cache` and names this server in `connect-src`: its policy
  depends on the configuration (ADR-0003, amendment 2026-12-26). Over HTTP, text, code, SVG and WebAssembly of 1 KiB to 16 MiB leave
  in gzip, level 1, for clients that take it (`fdash-server` `http/gzip.rs`, as JSON does), packed anew for each request while the
  file is read; nothing is kept, so a changed file is never served old. Such an answer has `Vary: Accept-Encoding` and no `Content-Length`. The files of the web app go out in the same way ([PWA](pwa.md)). Clients never build this URL: `CoreClient.pluginAssetUrl`.
- Capability URLs (C-33). `GET /plugins/:id/file-url?path=` (`CreateFileUrl`) answers a token for
  one file the caller may read, only for an enabled plugin whose manifest grants
  `permissions.fs: "read"`. The token is `<payload>.<HMAC-SHA256>` in base64url (`UrlSigner`
  port, `RotatingUrlSigner`: HMAC-SHA256 with a random in-memory key per day, the previous day's
  key still verifying): it names the path, the user, the
  plugin and the expiry (3600 s), so nothing is stored. `GET /public/files/content?token=`
  (`ReadContentByCapability`, no identity, cookies ignored) checks the signature, the expiry and
  that the plugin is still enabled and may read files, then reads as the token's user (access
  checked again). Answers support `Range` (shared with `GET /fs/content` in
  `fdash-core-api` `streams/content_answer.rs`), carry the file content CSP, `nosniff`, `Access-Control-Allow-Origin: *`,
  exposed range headers and `Cross-Origin-Resource-Policy: cross-origin`; `OPTIONS` answers a
  preflight for `Range`. The type goes by the ending of the name, never by the content, so an `<img>` that draws the URL asks
  with `crossorigin="anonymous"`: a browser refuses a picture sent as text, JSON or PDF only to a request without CORS. A restart ends every token. The token is in the query because it carries
  the path and may be longer than a path parameter.
- **`/public/`** (`PUBLIC_PREFIX`) is what a proxy with a login lets pass, in one rule. The name says that no login is asked for, not
  that the content is public: fdash itself checks a signed key of its own in every request below it, but for the files of plugin pages, which
  hold no user data. Below it routes are ordered by kind (`/public/plugins/...`, `/public/files/...`). A route lies there exactly
  when it answers without a user and needs a token; `contracts/src/http/public-routes.test.ts` holds that and names the two exceptions,
  the page files (no token) and `/health` (no user, behind the login). `login-bypass.test.ts` compares the rule in
  `deploy/authelia/configuration.yml` with the prefix, `public-routes.conformance.ts` asks a core, and `deploy/verify.sh` a running Authelia.
  A proxy decodes a path before it compares it, so `/jobs/..%2Fpublic%2Fa` passes that rule too. `match_route` therefore refuses, for every
  route behind the login, a decoded parameter with `/`, `\`, `%`, `?` or `#`, or that is `.` or `..`; a test over all routes tries it. The
  check belongs to fdash for good: no rule of a proxy can replace it.
- `GET /plugins` lists each plugin's `viewers` and `fileTypes` (icons sanitised by the discovery
  with the command icon sanitiser, ADR-0026). The host offers capabilities `frame.v2`,
  `frame.viewer.showing` (OQ-12) and `frame.viewer.neighbours` among others; `frame.v1` (frame protocol 1) is withdrawn (M5-7).

Web side:

- Which viewers open a file is pure web-core (`plugins/viewers.ts`, `viewersFor`): the user's
  choice per extension (settings `defaultViewers`), else extension, MIME type (guessed from the
  extension, `file-match.ts`) and file type, a third-party plugin before a built-in one on a tie
  (decisions-log). File types resolve the same way (`resolveFileType`).
- A viewer is a tab (ADR-0038): the kind `viewer` (web-core `tab-kinds/viewer/`), whose data are the viewer, the file
  it shows now and the tab it came from. `viewer-tabs.ts` holds the rules: `openViewer` (a new tab beside the one it came
  from, or the tab that shows the file with that viewer already), `leaveViewer` (`close` for Escape and Back, `keep` for
  the key of View; a locked viewer is only left), `switchViewer` and `followShownFile`. Which tabs are on screen
  says `tabsOnScreen` (web-core `layout/`).
- What the tab shows is the viewer's `page`, in a frame, or its `screen`, drawn by fdash ([The screen of a viewer](described-screens.md#the-screen-of-a-viewer)).
  All that stands here on opening, leaving, switching and the files around is the same for both.
- A file opens by its name at once, before the content probe answered (`OpenedByName`, `open-by-name.ts`; the rule for every viewer, whoever
  draws it). Until then the tab is a guess (`ViewerData.byName`, asked by `isSureTab`): its viewer loads and reads, but nothing of it is seen.
  - The guess is stored with the tab, so a tab that is still one after a reload is asked about again (`OpenedByName.left`, `resume`). It cannot
    leave for a window of its own (`isDetachable`), where nobody waits for the answer.
  - Content that tells another viewer puts that into the same tab, or shows the tab that has the file in it already, unless the user went on
    to another tab meanwhile; content that no viewer opens closes the tab and asks "Open with", again only while the user is there. A probe that fails, as for a file that went
    away, leaves the name to decide, and the viewer says what is wrong. Choosing a viewer ends the guess. An answer that is known already, or
    a name that no viewer opens, needs none of this.
  - A page in such a tab hears `shown: false` and has no focus. It may read; what changes something or is told to the user waits, and is done
    once the viewer is known to be right, or never (`heldCalls`, `held-calls.ts`: a new call does not compile until it is put into one of
    the two groups).
- fdash has no button in the header of a tab. "Open with…" and "Move to a new window" are in the menu of the tab: the first on every tab with a file, also when no other viewer opens it, as the question offers Download too (owner decision 2026-12-28), the second while it can run. "Plugin settings" (`tab.pluginSettings`) is there on every tab that a plugin draws (`pluginOf`, from the id of the viewer or the page) and opens the page of that plugin in the settings, which every plugin has. Only a window of its own has some: the menu of the tab at the start ([detached-windows.md](detached-windows.md)) and, at the end, "Attach back"
  (`HEADER_COMMANDS`). No X: the tab has one (owner decision 2026-12-25). A page in a frame has the name in its header; it does not fill the header itself yet.
- Where a viewer or a plugin's page opens is one function, `openBeside` (`tab-kinds/open-beside.ts`; owner decision
  2026-12-25): at the end of the panel opposite the tab it came from, so that stays in view, or right behind it in the
  single layout. A full panel is said and nothing opens. When such a tab goes, its panel shows the tab it covered
  (`successorIn`, from the panel's `shownBefore`, which `shown-before.ts` keeps after every action).
- Commands `entry.view` (F3), `entry.openWith`, `viewer.switch` reach the app
  through `ViewerControls` in the command context (`useViewers` in `features/viewers`); they act on
  exactly one file. The file menu lists View and Open with; the phone has them in More.
- Opening a file (`entry.open`: Enter, a double-click, a tap; owner decision 2026-12-22) is
  web-core `commands/open-file.ts`: a file a VFS provider opens on Enter is mounted
  (`BrowseContext.mountFile`), any other opens in its default viewer, and a file no viewer opens
  gets "Open with…", which always offers Download after the viewers. Tap or Enter never downloads.
  `GET /plugins` lists each plugin's VFS providers with their extensions (API 5.3.0), and the
  app's `mountFile` asks `GET /mounts/providers` only for a name one of an enabled plugin's
  providers matches (web-core `mayOpenAsFolder`, from the plugin list the query cache keeps and
  `plugins.changed` refreshes); every other file opens without that request (m6-plan item 17).
- **Editors** (`contributes.editors`, ADR-0061 decision 6) are viewers in all of the above: one kind of contribution with a list and a map of choices of its own
  (`OpenerKind`, `CHOICES_SETTING`: `defaultViewers`, `defaultEditors`), ranked by the same `viewersFor`, shown in a tab of the same kind. An editor names
  a `screen`, never a page, and ids of viewers and editors of a plugin differ, so the id in the tab says which it shows.
  - `entry.edit` (F4) is `entry.view` (F3) for editors. On a tab, the key of the other kind puts the other one in its place and the key of the shown kind goes back
    to the list (`showTab`); a window of its own only switches. A user's own binding of either command wins, in such a tab too.
  - Where no editor is installed, nothing of editing shows: the command is not offered (`Command.isOffered`), which bars, menus and "Open with" ask. Its page
    never asks whether something is an editor.
  - `switchViewer` to another screen hands the places of the texts on (`handedOn`): each file is where it was left last, also when the screen before says it only
    as it goes out of sight.
- A plugin's own page is a tab too: the kind `page` (web-core `tab-kinds/page/`, drawn by `apps/web/src/tab-kinds/page/`),
  declared in the manifest's `contributes.pages` (capability `frame.tab`; `check_manifest.rs` refuses a command that names
  an undeclared page). A command that names a page never reaches the core: `pluginCommands` runs `openPage`, which adds a
  new tab beside the active one. Its data are the page's id and title,
  the folder, the opener, the files it was opened with and its saved state. The files are never stored; the first saved
  state replaces them. `tab-page.ts` (`features/viewers`) is the one place that says what differs between a viewer's page
  and an own one. `FrameHost` refuses file calls of the slot `tab` with `UNSUPPORTED`. Escape is the page's, Back
  (`page.back`) shows the list and leaves the page open. Its tab can move to a [window of its own](detached-windows.md).
- Files dropped on such a page (capability `frame.drop`): `PageView` registers the page's place in `DropZones`, web-core
  `dropAt` answers `hand`, and the items go through `FrameDesk.giveFiles` to the page's `FrameHost` (message `files.dropped`)
  and, by `handFiles`, to the tab's files.
- A view that wants the focus for its page puts it on the page's place (`FrameSlot`), from where it goes into the page once
  that has started. So a menu that closes after the page was opened does not take the focus back to the list.
- Frames live in one layer (ADR-0038): an iframe that is moved in the document loads again, so
  `FrameLayer` (`apps/web/src/features/frames/`), a sibling of the layouts in `AppShell`, draws every page
  with the ui-kit `PluginFrame` and nothing else does (`plugin-frames.test.ts`). Which frames exist is
  web-core `keepFrames` (shown ones, and hidden ones up to `HIDDEN_FRAMES`). A view draws a `FrameSlot`,
  an empty box that tells the `FrameDesk` its rectangle; a hidden frame keeps its last one. A page would swallow a drag
  and would lie over what glides, so whoever needs it calls `useFrameCover`: `"pointer"` while something is dragged or a
  floating panel is open (`FrameCovers`), `"all"` under a drawer, `"hidden"` while the phone's pages glide.
- What a viewer's tab draws is `apps/web/src/tab-kinds/viewer/`: the ui-kit `ViewerFrame`, a region with a header and the
  slot of its page, in its panel or alone in a window of its own (`form`). `useTabPages` says what each page loads and what its calls do. The page is in
  `<iframe sandbox="allow-scripts">`, its URL from `CoreClient.pluginAssetUrl` plus the theme in
  the fragment (contracts `frameThemeFragment`, the `FRAME_THEME_TOKENS` read on the UI root
  through `Platform.themeTokens` when the viewer opens; the URL stays the same afterwards). The
  SDK's head script (`@fdash-app/plugin-sdk/page/fdash-theme.js`, a classic script the page
  references first in its head and ships among its own files, so the page CSP allows it) applies
  them to the page's root before its first paint; the page is shown at once (m6-plan item 17, no
  hiding until `init`). Until that paint the frame shows its own background, `list-bg` like the lists and the SDK's
  `fdash-page.css`, so a panel keeps one colour while a page loads. It is opaque, or fdash's placeholder under it would
  show through and flash. Its frame is named after the file and the viewer, as the focus goes straight into it. The fragment carries only the theme, never the channel's token. The page talks to
  fdash only through `postMessage`: `Platform.connectFrame` (browser: `infrastructure/frame-channel.ts`)
  delivers only messages whose `event.source` is that frame's window, and web-core `FrameHost`
  validates each message (`FrameToHostSchema`), the params and results of each call (`FRAME_RPC`),
  allows file calls only to plugins with `permissions.fs: "read"` and `invokeCommand` (fire and
  forget, `null`, no arguments: M5-8) only for the page's own plugin. A frame's window object
  survives a navigation, so the channel serves only the first document: `FrameHost` takes nothing
  before `ready` and closes on a second `ready`, and `connectFrame` closes on the frame's second
  `load` (M5-7). A navigated document can post before that `load`, so frame protocol 2 binds the
  channel to the first page with a token: `connectFrame` draws 128 random bits per connection
  (`frame-token.ts`, Web Crypto only), `init` carries it, the SDK sends it with every later
  message (`rpc.call`, `key`, `focus.leave`), and `FrameHost` closes on a frame message without
  it. Posts go to target `"*"` (the frame's origin is opaque), so the answer to a call the first
  page made just before navigating can still reach the next document until the second `load`.
  The SDK validates a call's params before posting it (M5-26). `init` carries the theme
  (`FRAME_THEME_TOKENS`), the locale, the file and the keys the app keeps (web-core `pageKeys`: those of the
  tab's kind (Escape, F3 and, with two panels, Tab), and those for tabs, the other panel, the buttons and the jobs). The page lives as long as its tab, so
  `context.changed` tells it a changed language, keys, those of its shortcuts, settings, kind of device or whether it is shown; file content comes from `file.url`
  (`CoreClient.pluginFileUrl`, an absolute capability URL). A viewer's `FrameHost` asks for the
  opened file's URL when it is made, while the frame loads: `init.fileUrl` carries it when it came
  by `ready`, else it answers the page's first `file.url` for that file; either way it is used
  once and later calls reach the core (m6-plan item 17).
- Shortcuts of a page (`contributes.viewers[].shortcuts`, `contributes.pages[].shortcuts`) are entries of the one keymap, as those of
  described screens are ([Shortcuts](described-screens.md#shortcuts)). `init` and `context.changed` carry the keys each name has now (`shortcuts`, web-core
  `pageShortcuts`), and the SDK (`page-shortcuts.ts`) finds the name by `pressedShortcuts` of contracts, the same rule for both, and takes the first one with a handler. A press a handler took
  ends there; any other is looked up in `appKeys`, so a page that has nothing to do for F5 does not let the browser load fdash again.
- A viewer never waits forever (m6-plan item 16): `useFrameHost` reports a page that has not said
  `ready` within 15 s (`PAGE_START_LIMIT_MS`: its files did not load) and the desk tells `ViewerFrame`, which shows a
  banner with Retry, which loads the page again in a new frame element (files cannot be dropped on it
  meanwhile); the SDK fails a frame
  call fdash has not answered within 20 s (`FRAME_CALL_TIMEOUT_MS`, `IO_ERROR`); and the built-in
  viewers show a failed content read with Retry (a new URL, the read again).
- `@fdash-app/plugin-sdk/web` `connect(window)` is the page's side: it says `ready`, accepts messages
  from the parent window only, keeps the token of the first `init`, validates them, applies the
  theme to the root element, forwards the announced keys and offers `call`, `fileUrl` (its first
  call for the opened file answers with `init.fileUrl` without a message), `onFocus`,
  `onContext` (message `context.changed`: always the whole context, so `FrameHost` reads the settings
  when the app does not know them, sends only the newest and nothing the page knows already; the image viewer follows its size setting),
  `giveBackFocus`, `showing`, `rendition` (capability `frame.renditions`; its first call for
  the opened file answers with `init.rendition` by `preloadedRenditionFits`) and `settings`
  (capability `frame.settings`, frame call `settings.get`: the plugin's settings without secrets,
  read by the host while the page loads) and `saveSettings` (capability `frame.settings.set`, frame call
  `settings.set`, ADR-0052).
- The settings of a plugin with an open page that uses them are a query of `useTabPages`, which `plugin.settings.changed` reloads
  by revision. `pagePluginSettings` (`apps/web/src/features/plugins/`) reads and saves them for the page: one change after the other, to the set of this
  kind of device, on `CONFLICT` once more from the newest. web-core `pageSettings` gives the values that hold on the device and
  `pageSettingsProblem` refuses secret and undeclared fields before anything is sent.
- **View state** (ADR-0038, capability `frame.state`): a viewer's page saves where the user is with the frame
  call `state.save` (`page.saveState`, throttled by the SDK's `StateSaver`, which names the file), any JSON of at most
  `VIEW_STATE_MAX_BYTES`. `checkViewState` (contracts) is the one check, used once by each of the SDK,
  `FrameHost` and the codec of the stored tab; it does not call itself and stops at a depth
  (`CHECKED_JSON_MAX_DEPTH`) and at the size, so nothing a page sends can make it fail. A stored tab whose state
  is refused keeps the tab. `ViewerData.state` holds it, `saveViewState` sets it, and a change of the file or of
  the viewer drops it (`viewer-tabs.ts`). A frame made for the tab hands it over as `init.state`; a page that
  lives on is told nothing. The built-in viewers save: pdf the page and the zoom, image a chosen
  scale of the image's own size.
- **Tasks of a page** (ADR-0045, capability `frame.tasks`): the frame call `task.start` reaches the shell
  (`usePageTasks`), which posts `startPluginTask` and remembers the tab that asked. The core's use case
  `start_plugin_task` marks the job as quiet; `listedJobs` (web-core `jobs/page-tasks.ts`) is the one place that
  leaves out quiet jobs that ended well, and the core's maintenance removes them ten minutes after their end
  (`JobRepository::ended_page_tasks`), those whose plan is gone too. `ListJobs` limits quiet jobs apart from the
  user's (`FinishedJobs`: 500 own, 100 with something to look at, 100 spent).
  `pageTaskStep` decides when the preview of the plan opens by itself: only while the user is in the page
  (`FrameDesk.hasUser`). The rule that an open preview is not replaced is in `usePlanPreview`; `unasked` marks a
  form or a preview the user did not ask for (ui-kit `Modal`). A page's `invokeCommand` has the same condition. `FrameJobs` (`plugins/frame-jobs.ts`)
  makes the message `job.changed` from all jobs, only those of the page's plugin, only when one changed.
  A job it told as unfinished that a list lacks is asked for by id (`FrameCalls.findJob`); one the core does not have
  ends as `failed`.
- **Data of a page** (ADR-0046, capability `frame.kv`): the frame calls `kv.*` go to the routes under `/plugins/:id/kv`
  and the use case `UsePluginData`, which hands them to the `PluginStore` that serves plugin code, always in the scope
  `user`. `SqlitePluginKvStore` keeps the bytes of each plugin in memory (it is the one writer) for the limit of all
  data of a plugin.
- The page shell is the SDK's (m6 item 18, A1): every page links `page/fdash-page.css` after the
  theme script and builds with `pageViteConfig` (`@fdash-app/plugin-sdk/vite`); the viewers use
  `viewerChrome` (status, note, Retry), `openViewer` (connect, locale, the reading region's name
  and focus) and `fileAccess`, the one rule for content URLs: kept until 30 s before they end, a
  new one asked once on 403 or 410 or a network error past the end, forgotten on any other network
  error, and for elements (`<img>`) asked again once on any failure. The PDF viewer reads through
  it with a pdf.js range transport (`pdf-input.ts`), so an expired URL is renewed mid-document
  and a failed range is asked again on Retry. `tooling/architecture/src/plugin-pages.test.ts`
  checks the pages, their builds and that a plugin's version is in its manifest only.
- The rendition a viewer asks (ADR-0034 amendment 2026-12-23): contracts `rendition-fit.ts`
  (`fittedEdge`, `defaultFittedEdge`, `preloadedRenditionFits`), shared by `FrameHost` (its first
  ask, from `FrameConnection.frameSize()`, with the hints item's `facts` so the core makes the
  smallest rendition when no placeholder is cached, whether or not the `thumbnails` module runs;
  again at the fitted size once the pixel size is known; at most 1024 on a phone only, not in a small panel)
  and the image viewer (its setting `auto`, by the same rule, and the zoom steps 1024, 2048, original).
- A viewer page that steps through its folder (the image viewer's Next and Previous) reports the
  file it shows with the frame call `viewer.showing` (OQ-12): `init.capabilities` tells the page
  whether the host answers it (`FRAME_CALL_CAPABILITIES`; the SDK's `showing` resolves `false`
  without a call on an older fdash), `FrameHost` takes it only from a viewer and only for a file of
  the folder the viewer was opened in, and web-core `followShownFile` changes the file of the viewer's tab (its
  name and the frame's follow, the page stays loaded) and puts the cursor of the tab it came from on it when that tab lists it, so closing the viewer leaves the cursor there.
- Which file comes next is fdash's answer, not the page's: the frame call `viewer.neighbours` (capability
  `frame.viewer.neighbours`) names the files around one, the first, the last, its place and the count, never the whole folder.
  The rule is web-core only. `steppedList` (`tab-kinds/`) says whose list counts: that of the tab the viewer came from
  while it shows the file's folder, with its sort, hidden files and narrowing; else the folder as a new tab would show it.
  `folderView` (`listing/`) sorts it once for the panel and the viewer. `fileNeighbours` leaves out folders and files the
  viewer does not open (`opensByName`: by the manifest, not by content) and looks the file up, so a step does not
  go through the folder again. A file the list hides counts at the place its sort gives it, only while it is the one asked for; so does one that was
  deleted, by the newest listing that had it (`useNeighbours` keeps that one for each viewer).
- apps/web `useNeighbours` keeps the folders of the viewers in sight loaded. When what the answer is made of changes (order,
  hidden files, narrowing, the files), `FrameHost` tells a page that has asked before `neighbours.changed`, and it asks again.
- `plugins/text-viewer` has no page but a screen that fdash draws ([text-viewer.md](text-viewer.md)).
- `plugins/image-viewer` is a page too: each image is a `Picture` (`src/picture.ts`) drawn in one
  layout box: the ThumbHash placeholder (`src/placeholder.ts`), a rendition sized to the stage,
  the original from a capability URL when zoom needs it or at once when it is not larger
  (`src/sources.ts`); fit and zoom (`src/zoom.ts`), pointer gestures (`src/gestures.ts`: swipe,
  drag, pinch; the picture area has `touch-action: none`), and Next and Previous in the
  order of `viewer.neighbours` (`src/image-steps.ts`; a host without it, as the native desktop app: the folder's images by name, which the page lists
  itself through `listDirectory`, `src/siblings.ts`), with their
  renditions fetched ahead (`src/rendition-store.ts`, at most three held). fdash's dialog keeps
  the opened file's title (OQ-12).
  An SVG file comes as plain bytes, which no browser draws, so the page reads it and gives it to the `<img>` as an SVG
  (`src/original-url.ts`): once, up to 5 MB, and only while it is the picture shown. A picture that loaded with a size is
  shown also when `decode()` refuses it or does not answer within 2 s; one without a size is not (`src/decoded.ts`).
- `plugins/pdf-viewer` shows PDF documents with pdf.js (`pdfjs-dist`, bundled by Vite). The browser's
  own PDF viewer cannot run there: the page CSP has `default-src 'none'` (no `object-src` or
  `frame-src`) and the page is sandboxed. A sandboxed page cannot start a worker either (its origin
  is opaque), so pdf.js runs its worker code in the page (`globalThis.pdfjsWorker`, a chunk of its
  own), reads the document through the capability URL in ranges, and uses its JavaScript image
  decoders (`useWasm: false`: the CSP compiles no WebAssembly). Its data files (character maps,
  Foxit standard fonts, the decoders) are copied by the build to `dist/ui/pdfjs/` under the names
  pdf.js asks for (`src/pdf-data.ts`, `vite.config.ts`). The files of
  its page: `main.ts` opens the document, `controls.ts` has the buttons and what the shortcuts of the manifest do, `pdf-view.ts` the column of pages and the
  zoom, `pdf-page.ts` one page. No links or forms yet.
  - A page is a `role="group"` named "Page 3", `aria-busy` until it is drawn: a canvas, hidden from screen readers unless
    the page has no text, and the text over it. It is drawn within one height of the view and lets its canvas go beyond three.
    Its size is that of the first page until it is read; `keepPlace` then holds the page in view where it is
    (`overflow-anchor: none`, as Safari has no scroll anchoring).
  - The text layer (`page-layer.ts`) is the `TextLayer` of pdf.js, made once the page is drawn and scrolling has
    rested for 120 ms (`rest.ts`), that of the page the header names first. Nothing waits while text is selected, Find and "Select all" read
    a page's text at once, and a screen reader that scrolls to a page finds the text after that rest. Chromium and
    Firefox skip that of pages out of view (`content-visibility`); WebKit would leave it out of "Select all". It scales with
    `--total-scale-factor` alone, so a zoom keeps it and the selection in it. The styles it needs are in the page's own style,
    from `web/pdf_viewer.css`.
  - Selecting (`layer-selection.ts`): while the mouse selects, an element fills each layer under its text, or the selection would
    jump to the end of the page between two lines. Chromium from 148 on and Firefox leave the selection alone over it; in older
    Chromium and WebKit it moves along behind the text reached (the way of pdf.js). A press beside the text starts at the
    nearest place in it (`place-beside.ts`), found in the direction the text there is read: from right to left, or on a turned
    page. Beside text that stands aslant the browser decides. Copying gives plain text, as the styled one is transparent.
  - Selected pages (`selected-pages.ts`) keep their text however far away they are, and those between that were never seen are
    read, at most 100; when that is not all, the header says so.
  - Search looks and answers as in the text viewer (`search-panel.ts`); `search-tool.ts` joins it to the document.
    `document-search.ts` goes through the pages from the one in view on and then counts, with a pause every 8 ms of work
    (`pace.ts`), and ends when the query changes. The text of a page (`document-texts.ts`) is read once and kept, up
    to 16 million characters; beyond that those used longest ago are read again. A damaged page counts as empty, and what is
    said of the whole document says it: "1 of 4, 1 page could not be read".
    `find-text.ts` makes the query an expression over the pieces of a page joined with line ends (`page-text.ts`): case is
    ignored, accents are not, a space is also a line end or the end of the page, a word broken at a line end is found
    with a hyphen there or without one, and typed quotes find printed ones. Without one, as pdf.js leaves out a soft hyphen and
    Chinese and Japanese have none; so "foobar" also finds a line that ends in "foo" before one that begins with "bar", which
    is accepted. Not found: what goes over the end of a page, and text in pictures.
  - Matches (`found-marks.ts`) are custom highlights (`found`, `current`) in the text layer, which is made at once for the page
    of the current match and let go when another one is shown, unless the page is near the view or selected. Like the selection
    they have a colour of their own (`--paper-mark`), the same in both themes, as the paper is white in both. Closing "Find" selects that match.

File types and icons (OQ-7):

- The core knows only kinds: root, folder, link, file and other items (`web-core/listing/file-type.ts`
  `entryIcon`, ui-kit `FileIconType`). Formats are file types that plugins declare in the manifest
  (extensions, MIME types, an SVG icon file); the discovery sanitises the icon and `GET /plugins`
  carries it as `iconSvg`. No plugin code runs per row.
- web-core `rowIcon(row, table)` gives a row its kind and, for a file, the type `resolveFileType`
  picks (the user's choice, then the most specific match, a third-party plugin before a built-in
  one); a disabled or failed plugin's types are not in the table, so its files fall back to the
  generic file icon. apps/web reads the table from the shared plugins query (`useFileTypes`) for
  the list and the Info sheet's type title.
- ui-kit `FileTypeIcon` draws a type's icon through `MaskIcon` (also used by `Glyph` for plugin
  command icons): a CSS mask of the SVG as a data URL in the colour of files, never inline markup.
- The built-in `plugins/file-types` is declarative only (manifest and SVG files, no code, no build):
  audio, image, video, text, document and archive, with the icons the list drew before.
