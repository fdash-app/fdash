# Prototype of a native desktop app in GPUI

A trial of a desktop app without Electron, made on 2026-12-25 and 26 on the branch `proto/gpui-desktop`. The question
and the proposed answer are in [ADR-0054](../adr/0054-the-app-logic-of-native-uis-in-one-rust-crate.md); what GPUI can
draw of a plugin's screen is in [gpui-elements.md](gpui-elements.md). Nothing that ships depends on it.

## Where it is and why there

`apps/desktop-native/` is a Cargo workspace of its own. The core's workspace (`rust/`) neither builds nor locks GPUI's
dependencies (699 crates with ours), its rules about crates (`RUST_CRATES`) stay as they are, and deleting the folder
removes the trial. It uses three crates of the core by path: `fdash-contracts`, `fdash-domain` and `fdash-json`.
`pnpm check` lints its tools, does not build it and leaves out the generated `shared/`. Its own checks, run in that folder:

```
cargo fmt --check
cargo clippy --workspace --all-targets --all-features
cargo test --workspace
node tools/export-shared.mjs --check     # needs `tsc -b` in the repository
```

## Architecture

```
 the core, unchanged       fdash-server desktop (a child process)
                             ▲  stdin and stdout, the link of the Electron app
 crates/core-link            │  starts it, frames, streams, the events; a thread of its own
                             │  Call { number, request }            Event::Reply, Event::Core
 crates/app-model          App::handle(Event, now) ─▶ Vec<Effect>      no framework, files, clock or threads
   state      tabs, panels, history, cursor, marks, filter, jobs, dialogs, menus, session
   data       shared/*.json: commands, keymap, menus, texts          exported from web-core and apps/web
   view       tabs(), path(), rows(range), status(), dialog(), menu(), job_bar(), screen::Screen
                 │ plain values with final texts                     ▲ events: key, row pressed, menu item 3, ...
 a drawing       ▼                                                   │
   crates/gpui-ui   GPUI: kit/ (button, field, icon), views/ (one file per part), theme.rs reads shared/theme.json
   crates/text-ui   the same views as text, 225 lines
```

- **Rule of the boundary.** A drawing sends what the user did and draws what the views say. It keeps only what no other
  drawing would have: scroll positions, the text field in use, the place of a menu, a held mouse button.
- **Commands by id.** A key, a menu row and a function key all end in `Event::Run` or its equivalent; the tables come
  from web-core, so a changed shortcut there changes it here after `export-shared.mjs`.
- **One source for looks.** `shared/theme.json` is computed from `packages/ui-kit/src/theme.css`, the icons from the
  ones `ui-kit` draws. A test vector file holds what web-core's rules answer (sorting, titles of tabs, formats, keys).
- **Rows by range.** The list asks for the rows on screen; 100,000 entries cost the drawing as much as 30.
- **Proof of the boundary.** `text-ui` draws the same app as text and passes the same keys; its tests hold whole pages.
  It needed no change of the model.
- **Described screens** (branch `feat/described-screens`, sessions copied to `shared/screens/`): the model applies the
  updates and makes the messages, GPUI draws table, form, filter, cards, facts, banner and buttons.

### Core in the process or beside it

Beside it, over the link the Electron app has. A crash of the core or of a graphics driver then does not take the other
down, the core stays the one writer with the same tests, and nothing in it changed. The price is one more process
(18 MB idle) and JSON between them. Calling `CoreApi` in the process would save that JSON, but would put file system calls
that can hang and SQLite into the process of the window. It can be done later behind the same port (`CoreCall`).

## Where the logic of the user interface should live

Measured with 100,000 entries: read the core's JSON (22 MB), make rows, sort by name. Linux container, one run each.

| Way                             | Read and rows | Sort   | Together | Note                                                    |
| ------------------------------- | ------------- | ------ | -------- | ------------------------------------------------------- |
| web-core in V8 (Node), as today | 95 ms         | 371 ms | 466 ms   | `Intl.Collator` called for every comparison             |
| web-core in QuickJS 2025-04-26  | 549 ms        | 993 ms | 1,542 ms | has no `Intl`: this run only compared plain code units  |
| Rust layer, native              | 253 ms        | 31 ms  | 284 ms   | the sort keys of names are made with the rows           |
| Rust layer as WebAssembly in V8 | 217 ms        | 31 ms  | 248 ms   | no imports; 2.7 MB, 0.67 MB with Brotli, size-optimised |

Part of the gain is the algorithm, not the language: web-core could avoid some comparisons as well.

| Way                                          | Maintenance                                          | Speed   | Readability                                  | Road to a phone                          |
| -------------------------------------------- | ---------------------------------------------------- | ------- | -------------------------------------------- | ---------------------------------------- |
| A. Rust port beside web-core, for good       | every rule twice, vectors catch only what they cover | best    | good in both                                 | bindings, or a third copy                |
| B. One Rust layer, WebAssembly in the web    | one place                                            | best    | good; React gets views and sends events      | the same crate through bindings (UniFFI) |
| C. web-core in an embedded JavaScript engine | one place                                            | weakest | two languages and a serialised border inside | an engine in the phone app too           |
| D. Shared data and vectors only              | tables once, rules twice                             | best    | good                                         | as A                                     |

**Recommendation: B, reached through D.** The prototype is built so: tables, texts, theme and icons are exported from the
web app, rules are written once more in Rust and held to web-core by vectors. If the native app goes on, the web app
takes the crate as WebAssembly part by part (listing first), and web-core shrinks. If it does not go on, nothing is lost.
Stopping half way is the bad outcome: that is A.

Not verified: the web app was not connected to the WebAssembly module, no UniFFI binding was made, and what a phone needs
(touch selection mode, one panel) is not in the crate.

## What works

Two panels with tabs (new, close, lock, move, saved between starts), folders and roots, breadcrumbs with the way back
down, typed paths, sorting, hidden files, history, type to filter, marking with keys and mouse, status lines, menus,
function keys, light and dark theme; copy, move, delete, rename and new folder as real jobs with progress, conflicts,
questions put off, cancel, resume, the list of all jobs; drag and drop between the panels; a plain text viewer (first
part of a file); described screens in an example program.

Known differences from the web app: rename asks in a dialog; no clipboard for files, properties, bookmarks, settings
pages, viewers of plugins, thumbnails, downloads and uploads; no splitter; links open as files; letter shortcuts follow
the keyboard layout; two date styles and English texts only; an invalid name can only be put off; fields and cells of
described screens are drawn but cannot be edited yet. Delete stays enabled in a read-only root; the core refuses it.

## Run it

It never opens the data of the installed app. Its data folder is `%APPDATA%\fdash-native-prototype`
(`$XDG_CONFIG_HOME/fdash-native-prototype` on Linux) and it refuses any folder at or below that of fdash. The first start
writes a configuration there with two roots and no drives:

- `home`, the home folder, **read-only**: the core refuses every change in it;
- `trial`, a folder with sample files in the data folder, where everything may be changed.

It does not start with a configuration that does not say `drives: false`.

```
pnpm build:rust
cargo build --release --manifest-path apps/desktop-native/Cargo.toml -p fdash-native
apps\desktop-native\target\release\fdash-native.exe
```

It finds the core beside itself or in `rust/target/ship/release`; `FDASH_SERVER` and `FDASH_NATIVE_DATA` name others.

## Measurements

### Windows

On the owner's PC, Windows 11, with its graphics card, 2026-12-26: both apps with the same folders, private memory
summed over all processes. The coordinating session measured them; this document only repeats its numbers.

| What                                | Native | Electron |
| ----------------------------------- | ------ | -------- |
| Processes                           | 2      | 6        |
| Idle, private memory                | 27 MB  | 126 MB   |
| Folder of 100,000 `.txt` files open | 54 MB  | 365 MB   |
| After scrolling in it               | 50 MB  | 508 MB   |
| Longest frame                       | 17 ms  | 36 ms    |
| Processor time                      | 0.33 s | 3.2 s    |

With a real graphics driver the native app is also the cheaper one in processor time; in the container below it was not.

### Linux

Linux container (Debian packages, Xvfb, 1280 x 800, no GPU) on the workstation, both apps from commit `25187221` or with
the same core, the same folders. **All drawing is software rendering**: GPUI on Mesa's lavapipe, Chromium on its own
rasteriser. Memory is the sum over all processes in MB.

| What                                              | Native         | Electron              |
| ------------------------------------------------- | -------------- | --------------------- |
| Processes                                         | 2              | 7                     |
| Idle, resident (proportional)                     | 191 (170)      | 680 (364)             |
| Folder of 100,000 files open                      | 352 (330)      | 890 (579)             |
| After scrolling 400 steps in it                   | 356 (334)      | 1,169 (852)           |
| Start to the first listing, 7 warm starts         | 0.18 to 0.22 s | 0.31 to 0.32 s        |
| Time between frames while scrolling, median, 95 % | 16.0, 16.0 ms  | 16.7, 16.7 to 16.8 ms |
| Longest frame                                     | 48 ms          | 33 to 50 ms           |
| Processor time of that scrolling (6.5 s)          | 5.2 s          | 3.3 s                 |
| Idle processor                                    | 0.2 %          | 0.1 %                 |
| Program with core, `tar.xz`                       | 17.3 MB        | 141.9 MB              |
| The same with Node and the built-in plugins       | about 53 MB    | 141.9 MB              |

How to read them:

- Processor time and frame times say little about a real graphics card. Both keep 60 frames per second here; the native
  app costs more processor time, because a software Vulkan driver runs its shaders.
- One wheel step moves fewer rows in the native app, so the two did not scroll equally far.
- Of the native idle memory about 54 MB are LLVM and 29 MB frame buffers of the software driver.
- The proportional numbers vary between runs with what else shares pages; resident memory counts shared pages of
  Chromium's processes several times. The truth for Electron lies between the two.
- The start is until the first listing is on the screen, with a warm disk cache and window animations off.
- The whole app without GPUI (`text-ui`) takes 5 MB, and 153 MB with the 100,000 entries. The entries are about 25 MB of
  it; the rest is the peak of one JSON answer, which the allocator keeps. The core sends all entries of a local folder at
  once whatever `limit` says. Pages from the core would bring most of it back, for every client. Not changed here.

Lines of code without blank lines and comments: `app-model` 5,493 (tests 1,233), `core-link` 898 (176), `gpui-ui` 3,559
(142), `text-ui` 225 (48), tools 373. For comparison: `web-core` about 11,700, `ui-kit` 6,200, `apps/web` 16,800, with far more features.

## What is missing to replace Electron

"GPUI has" means read in the source of version 0.3.0, not tried, unless said otherwise.

| Need                    | Windows                                                               | Linux                                                              |
| ----------------------- | --------------------------------------------------------------------- | ------------------------------------------------------------------ |
| Screen readers          | GPUI has AccessKit; roles and names are set here; no reader was tried | the same, over AT-SPI; no reader was tried                         |
| Input methods           | GPUI has it; our text field implements the interface; not tried       | the same (XIM, Wayland text input); not tried                      |
| Files dropped in        | GPUI has it; not connected                                            | GPUI has it; not connected                                         |
| Files dragged out       | **GPUI has none**; own OLE code needed                                | Wayland yes, **X11 none**                                          |
| Files on the clipboard  | GPUI reads them, **does not write them**; own code needed             | reading and writing not verified                                   |
| Tray icon               | **GPUI has none**; another crate                                      | **GPUI has none**; another crate                                   |
| Updates                 | nothing; an updater of ours (Electron's updater is lost)              | nothing                                                            |
| Installer, signing      | nothing; the present installer is made by electron-builder            | nothing; AppImage or packages to be made                           |
| High DPI                | GPUI follows the scale of the window; not tried                       | the same; tried only at 1x                                         |
| Old or missing graphics | Direct3D 11; its software fallback was not checked                    | Vulkan or a software driver of the system, which must be installed |
| Web pages of plugins    | **lost**, see below                                                   | **lost**                                                           |

**Plugins.** A plugin's own web page cannot be shown without a web view. The built-in and external viewers that are pages
today (images, video, documents, Shelve's present page) would be missing until they are described screens or drawn
natively; video and rich documents are hard natively. The ways out are a system web view only for such pages (WebView2,
WebKitGTK) or opening them in the browser. This is the largest cost of a change, larger than the file manager itself.

**GPUI itself** is before 1.0 and breaks its API between versions; both crates are pinned. The drawing is 3,559 lines, so
an upgrade or another framework touches those and not the model.

## Licences

Every licence in the lock file allows use in an AGPL-3.0-or-later program: GPUI is Apache-2.0, the collation data of ICU
Unicode-3.0, the icons (Lucide) ISC, three crates MPL-2.0. The text field follows GPUI's example `input.rs` (Apache-2.0).
A shipped app would need its notices in `THIRD-PARTY-NOTICES.md`.

## Opinion

Worth going on with, not worth switching to now. Memory, start and download are clearly better, and the slice was
small because the logic is not in the drawing. What Electron gives for free (web pages of plugins, updates, installers,
dragging files out, a proven reader and input method support) is most of the remaining work. Sensible order: described
screens for plugins, then the app model as WebAssembly in the web app, and the decision about Electron after both.
