# Prototype of a native desktop app in GPUI

A trial of a desktop app without Electron, made on 2026-12-25 and 26 on the branch `proto/gpui-desktop`. The question
and the proposed answer are in [ADR-0054](../adr/0054-the-app-logic-of-native-uis-in-one-rust-crate.md); what GPUI can
draw of a plugin's screen is in [gpui-elements.md](gpui-elements.md). Nothing that ships depends on it.

## Where it is and why there

`apps/desktop-native/` is a Cargo workspace of its own. The core's workspace (`rust/`) neither builds nor locks GPUI's
dependencies (703 crates with ours), its rules about crates (`RUST_CRATES`) stay as they are, and deleting the folder
removes the trial. It uses three crates of the core by path: `fdash-contracts`, `fdash-domain` and `fdash-json`.
`pnpm check` lints its tools, does not build it and leaves out the generated `shared/`. Its own check is one command, over every crate with all targets,
tests and examples included:

```
pnpm exec tsc -b && node apps/desktop-native/tools/check.mjs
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
questions put off, cancel, resume, the list of all jobs; drag and drop between the panels; the text and the image viewer
("Text viewer", "Image viewer" below); on Windows the web pages of plugins, PDF among them ("Pages of plugins");
described screens in an example program.

Folders are read by `GET /fs/list/parts` (ADR-0057) and shown when the last part is there. A reload sends the
tag of the listing that is shown, and an unchanged folder is not transferred again.

The line between the panels is dragged, and a double click puts it back in the middle; the header and the status lines follow, and the
next start has it where it was. The layout itself keeps both panels at least `--fd-panel-min-width` wide. Left out, as each is a rule of
web-core (`layout/split.ts`) that would be written again: moving it with keys, the tip with the ratio while dragging, the snap to the
middle, and rounding to a tenth of a percent. At the smallest width the columns for extension, size and date take 266 of the 280 pixels, so
names are not readable; the web app has the same widths (`--fd-details-columns`).

Known differences from the web app: rename asks in a dialog; no clipboard for files, properties, bookmarks, settings
pages, thumbnails, downloads and uploads; links open as files; letter shortcuts follow
the keyboard layout; two date styles and English texts only; an invalid name can only be put off; fields and cells of
described screens are drawn but cannot be edited yet; no windows of their own for tabs of plugins. Delete stays enabled in a read-only root; the core refuses it.

## Text viewer

F3 or Enter on a text opens it in the other panel, as in the web app, for files of any size.

- **Works as the plugin's page:** a window of the file in memory over `fs/content` with ranges, the core's text scans
  (ADR-0051) for lines, counts and matches, a scrollbar as long as the real file, Ctrl+Home and Ctrl+End, search in the
  whole file with the number of matches, "Line…", line numbers, wrapping, "Follow", the encodings, selecting and copying,
  the header, the keys and their texts. The options are the same stored ones; the tab opens again at its place.
- **Where it is:** `app-model/src/text/` (3,646 lines), without a framework; the drawing is 579 lines and only paints
  rows and reports sizes. `text-ui` draws the same viewer. Encodings, where a part of a file
  may begin and end, the scrollbar and typed line numbers are held to the plugin's own code by vectors
  (`tools/text-vectors.mjs`); wrapping, search and "Follow" by tests of ours only.
- **Differences from the web app:** Ctrl+A selects the whole file, not only the loaded part, and a selection
  over 2 MiB is not copied but answered with a message; the width of a line is counted in columns of a fixed font; Tab in a panel of the viewer stays in
  its field; no tooltips, the key is in the accessible name; a screen reader gets the header and the status, not the text.
- **Needs the plugin `text-viewer` enabled:** its token is what the core's scans are asked with.

## Image viewer

F3 or Enter on an image opens it in the other panel. All pictures are renditions the core makes (ADR-0034), none is the
file itself.

- **Works as the plugin's page:** fitted at first and never enlarged for it, `+`, `-`, `0` and `1`, double click, dragging,
  the wheel and the arrow keys for an image larger than the panel, a swipe sideways; the images of the folder with Page Up,
  Page Down, Space, Home, End and the arrows, `2 of 9 · name` and `Fit · 16 %` in the header; the stored option "Image size".
  The cursor of the list follows, and the tab opens again at its image and zoom.
- **Memory is bounded:** the shown picture is decoded, the encoded renditions of its two neighbours are held, nothing
  else. The neighbours are read only after the shown one is decoded, and a step cancels what nobody waits for any more. The
  old picture stays until the next one is decoded. Images in hidden tabs hold nothing.
- **A larger zoom asks for a sharper rendition,** up to the largest one of 2,048 pixels.
- **Where it is:** `app-model/src/image/` (1,055 lines) and 241 more that connect it to the app and the core; the drawing
  is 326 lines, which decode away from the window's thread with the decoders GPUI brings and paint one rectangle. Sizes,
  zoom steps, the choice of a rendition and which files are images are held to the plugin's own code by vectors
  (`tools/image-vectors.mjs`); stepping, moving and loading by tests of ours only.
- **Differences from the web app:**
  - GIF, BMP, AVIF, SVG and ICO have no rendition: they open in the page of the plugin `image-viewer`, so a browser is
    started for them, and stepping from a photo onto one shows a message in place of the picture;
  - past 2,048 pixels the picture is soft, and a line says so; the web app takes the file itself there;
  - no blurred placeholder while a picture loads (decided 2026-12-26). Nothing flashes without it: a step keeps the old
    picture until the new one is decoded, and an image that opens has the background of the lists until then;
  - no square pixels at a large zoom: GPUI has only smooth scaling, on Windows and Linux;
  - no scrollbars, and no zoom with two fingers;
  - Next and Previous follow the list the image was opened from (order, hidden files, filter), as in the web app. When that list does
    not show the image any more (filtered, deleted, or the tab went elsewhere), the images known before stay; the web app puts
    it where it would stand in the list of now. An image opened again at a start steps as a new tab would show the folder;
  - the plugin's page goes by name and leaves hidden files out: the app does not offer pages the call `viewer.neighbours`;
  - names are put in the same order whatever the language of the system; the web app follows that language.
- **Needs the plugin `renditions` enabled;** the option is read from the plugin `image-viewer`.
- **Open item:** renditions of GIF, BMP, AVIF, SVG and ICO, made by the core's plugin `renditions`. Then the web app gets
  small pictures of them too, and the native viewer needs no page for them. The app itself gets no codec.

## Pages of plugins

A plugin's page works in a panel on Windows: PDF, images without a rendition, and tabs of their own that a plugin's
command opens. The page is the built one of the web app, in the same sandboxed frame, over the same frame protocol 2.

- **The host's side is in the app model** (`app-model/src/page/`, 1,420 lines, and 1,391 that connect it to tabs, focus, jobs,
  plans and the core). It knows no browser: a drawing says that one is there, what the page said and where the focus is, and
  gets messages to post and wishes for the focus. WebView2 and WebKit are the same to it.
- **Held to the web app's host by shared cases:** `tools/page-cases.mjs` plays 38 sequences through `frame-host.ts` and writes
  down every message and call: `init` with token and version, calls and refused calls, state, theme, settings, keys, focus,
  tasks. Which pages stay loaded (80 cases), which viewer a file gets, keys, theme and settings are held by vectors. Which call a
  page may make and what it carries comes from `FRAME_RPC` in the contracts, generated for Rust. Tabs, start limit, Retry, plans and
  the focus between app and page are held by 20 tests of ours.
- **Drawing:** `gpui-ui/src/web/` opens a web view for each page the model keeps, puts it where its panel is, answers
  its requests from the core and keeps its place free in the drawing. It uses only the interface of `crates/web-view`.
- **Limits:** a page has 15 seconds to start, then the panel offers Retry. Shown pages stay loaded and one hidden page more; the
  others are ended and come back at the state they saved. With the last page the browser ends.
- **Keys:** the page hands back the app's keys, as in the web app. F6 and F10 give the focus back even when a page no longer
  answers; Tab goes in again.
- **Differences from the web app:**
  - no "Open with…"; the stored choice of a viewer is respected. File types that plugins define are not read, only
    extensions and MIME types;
  - forms of plugins are not supported: the command is cancelled with a message. A proposed plan is shown with its first 8 operations, without
    ticks to leave some out;
  - only commands that open a page are offered, in the app menu, and their condition `when` is not looked at;
  - files cannot be dragged onto a page, and what is dragged over it is hidden behind it;
  - pages are told English.

### Pages below the drawing

Since the merge of `proto/pdf-on-wayland` (2026-12-26) the page lies **below** what GPUI draws, on both systems. Menus, messages,
the jobs and dialogs lie over it with round corners and shadows, and a dialog dims it. No holes, no picture in its place.

| System        | How                                                                                                      | Fallback, `FDASH_WEB_ABOVE=1`       |
| ------------- | -------------------------------------------------------------------------------------------------------- | ----------------------------------- |
| Windows       | WebView2's own window below; GPUI draws above it through our copy of its renderer (`vendor/`, one value) | holes, and a picture below a dialog |
| Linux Wayland | WebKitGTK in `fdash-web-engine`, a layer below the window (subsurface)                                   | GPUI draws the engine's pictures    |
| Linux X11     | X11 has no such layer: GPUI draws the engine's pictures, so everything lies over them all the same       | the same                            |

- **The window is transparent only while a page is shown.** The rest of the window has its background painted around the page's place
  (`web/below.rs`). **The cost:** all text in the window changes from coloured (ClearType) to grey smoothing while a page is shown, and
  back. Counted in GPUI's own drawing of four rows: 896 of 994 pixels of text are coloured without a page, 0 of 802 with one. A
  person has to say whether the change disturbs; the other choice is grey text always.
- **Mouse on Windows:** the browser has it. While a menu or a dialog is open the app takes it for the whole window, so a click beside
  a menu closes it. On Linux the app hands on mouse, wheel, keys and typed text (`web/input.rs`).
- **An engine that never asks for its page** is replaced after 5 seconds, twice at most (`web/guard.rs`).
- **Closing the window closes the pages first,** so no process of a browser outlives the app.
- **A copy that no longer fits GPUI** fails `tools/check.mjs`; cargo would only warn, and all menus over a page would be hidden.
- **When the engine on Linux crashes** the panel offers Retry. Found on the way: WebKit's processes had inherited the socket, so the
  app did not notice.
- **GIF and SVG on Linux are right** (2026-12-27, WebKitGTK, image viewer of `dev`): an animated GIF plays and zooms, an SVG is drawn.
  The GIF of the earlier trial, which was not shown, was a broken file of ours; an SVG was refused because the core sends it as plain
  bytes, and the viewer names it an SVG itself now.
- **Find in a PDF** (viewer 1.5.0) works in the panel on Windows and Linux: the first Escape closes the search, the second the viewer.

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

#### Text viewer

The same PC later that day, with the owner's session disconnected, so nothing was drawn on a screen and Windows gave the
native app only four frames a second: **frame times of the native app could not be measured there**, and nobody has seen
the viewer on Windows yet. An invented text of 5 GiB; private memory of all processes, core included.

| What                                              | Native | Electron     |
| ------------------------------------------------- | ------ | ------------ |
| Processes with the text open                      | 4      | 7            |
| Two panels, no text                               | 111 MB | about 300 MB |
| Text open                                         | 113 MB | 384 MB       |
| After 400 wheel steps                             | 105 MB | 362 MB       |
| After jumps to the end and dragging the scrollbar | 105 MB | 410 MB       |

This was a build that drew without a pause for the frame times. The plain build, one run: 82 MB with two panels, 84 MB
with the text open, 75 MB at its end.

#### Why the numbers do not compare: two kinds of private memory

The table with 27 MB and this one do not measure the same. Windows tells two numbers: the **private working set** (what is
really in memory now; the column "Memory" of the task manager) and **private bytes** (all that is reserved, in memory or
not). The build of the first measurement (`fc0a548d`) and the present one, measured twice in turn on the same day, idle with
two panels:

| MB                                 | First build   | Present build |
| ---------------------------------- | ------------- | ------------- |
| The app alone, private working set | 28.0 and 27.9 | 28.0 and 28.1 |
| The app alone, private bytes       | 59.8 and 68.5 | 68.6 and 68.7 |
| App and core, private working set  | 38.8 and 39.0 | 38.8 and 38.9 |
| App and core, private bytes        | 71.7 and 81.0 | 81.4 and 81.2 |

So the app did not grow. 27 MB fits the private working set of the app without the core, 82 MB is private bytes with it.
Which kind the first table used was not written down, so this is the likely explanation, not a proven one. Drawing in
software is not the reason: the driver of the graphics card is loaded, not Windows' software one. **Compare only within
one table**; the one below has both kinds.

#### Image viewer

The same PC, still without a screen, 2026-12-26. 37 invented pictures, most of 12 megapixels (JPEG, PNG, WebP), nothing
cached; one run of each app with the same keys. All processes, core and its plugin included, in MB as private working set
(private bytes):

| What                              | Native    | Electron  |
| --------------------------------- | --------- | --------- |
| The list, before a picture        | 39 (81)   | 151 (291) |
| A picture open, fitted            | 67 (107)  | 235 (489) |
| Four pictures on                  | 78 (126)  | 250 (441) |
| At 100 %                          | 107 (174) | 251 (447) |
| 20 pictures further               | 114 (154) | 258 (547) |
| 132 more steps through the folder | 114 (167) | not done  |
| Closed                            | 112 (155) | 257 (512) |

About 46 MB of the native numbers are the process of the core that makes the renditions; the app itself has 57 MB (its
private working set). With 132 more steps it stayed there, so memory is bounded; it does not give all of it back at once
when the picture is closed. Electron shows the file itself at 100 %, the native app the largest rendition. **Frame times of the
native app cannot be measured without a screen**; Electron's longest was 54 ms while dragging and 365 ms while stepping.
Nobody has seen the viewer on Windows yet.

#### Pages of plugins

The same PC, still without a screen, 2026-12-26: an invented PDF of 40 pages in the plugin's page, one run of each app with the
same keys. All processes, core and browser included, in MB as private working set (private bytes):

| What                         | Native                           | Electron     |
| ---------------------------- | -------------------------------- | ------------ |
| The list, before the PDF     | 70 (111)                         | 153 (257)    |
| The PDF open                 | 181 (286)                        | 207 (326)    |
| The page closed, 2.5 s later | the browser is gone, 0 processes | not measured |

Before the first page the app has no browser; with one it is a small gain only, as both then run Chromium. This was measured with
holes; with the page below, the browser had 176 to 183 MB and the app 64 to 98 MB (private bytes, another run).

##### Why 70 MB here and 39 MB under "Image viewer"

**Not the plugins that were compiled, as was written here before, but the driver of the graphics card.** It compiles the shaders of
the app when its cache is empty, and the app keeps that memory. The trial has a home folder of its own, so the first start always has
an empty cache (`AppData/Local/AMD/DxCache`). Private working set (private bytes) in MB; the numbers hardly move with time:

| Seconds after the start          | 2        | 8 to 10  | 30       | 60       |
| -------------------------------- | -------- | -------- | -------- | -------- |
| Empty folder: app                | 59 (99)  | 59 (99)  | 59 (99)  | 59 (98)  |
| Empty folder: core               | 10 (12)  | 10 (12)  | 10 (12)  | 10 (12)  |
| Empty folder: all with `conhost` | 70 (111) | 70 (111) | 70 (111) | 70 (111) |
| Second start: app                | 28 (69)  | 28 (69)  | 28 (69)  | 28 (69)  |
| Second start: core               | 10 (11)  | 10 (12)  | 10 (12)  | 10 (11)  |
| Second start: all                | 39 (81)  | 39 (82)  | 39 (81)  | 39 (81)  |

The sample asked for at 4 seconds of the first run came at 8, because the question to Windows took that long. No plugin host runs
until something needs one. Which of the two it is was tried one by one, 3 seconds after the start:

| Removed before the start  | App | Core |
| ------------------------- | --- | ---- |
| Only the driver's cache   | 59  | 10   |
| Only the compiled plugins | 28  | 11   |
| Nothing                   | 28  | 10   |

- **It does not go back** within 60 seconds of the same run, only at the next start.
- **On a real computer** it should happen at the first start and whenever the driver throws its cache away (a new driver, a new
  version of our shaders). That is expected, not measured.
- **The compiler of plugins** is a process for each plugin, one after another, from 2.2 to about 3 seconds after the start: 0.1 to 0.5 s each
  and up to 96 MB of private bytes, then gone. It leaves nothing in the core.

**Seen on Windows,** through messages posted to the windows and `PrintWindow`, as in the trial: PDF, a GIF in the image viewer's page
and a trial page of ours (`tools/trial-plugin/`) with state, kept data and a message; Tab, Escape, F6 and a click give the focus over and back; a menu, a
dialog and the list of jobs over the page, and clicks on and beside them; the size of the window; the tab with its page back after a restart; the
browser gone after the last page. The pictures of the whole are put together by us from the browser's part and GPUI's own drawing.

**Open: a PDF that stays empty in `PrintWindow`.** The toolbar and the frame of the page are there, the sheet is not, and it does not come
within 8 seconds. It has nothing to do with the order of the layers. Each number is a series of starts, the picture taken 4.5 seconds after F3:

| Way                                                | Empty               |
| -------------------------------------------------- | ------------------- |
| Page below the drawing                             | 2, 5 of 25; 6 of 20 |
| Holes, before the merge and after                  | 9 of 25; 3 of 20    |
| Below, Windows' occlusion check of the browser off | 4 of 25             |
| Below, browser without the graphics card           | 3 of 25             |

- **The browser has the sheet.** Asked for a picture of its own (`CapturePreview`), it gave the full sheet in the empty cases too; once it did not answer
  within a second.
- **It also hands it to Windows.** One empty and one full start were recorded in the browser: in both, every frame, the last one too, was drawn
  and presented (`DXGISwapChainImageBacking::Present`, then the commit of DirectComposition). One recording of each is little.
- **A new size of the window heals it:** all 6 of 6 empty ones below, 2 of 3 with holes.
- So the picture is lost **after** the browser: in Windows' composition, or only in `PrintWindow`, which may read an older frame while
  no screen is connected. This looks like the fault told of in zed 66368 (a resting page stays empty until resized), but that one follows a fault of
  the graphics card, and none was seen here.
- **Not known:** whether a person at a screen would ever see it. No timer or forced repaint was added. Two minutes at a real screen decide it:
  open a PDF twenty times with `tools/try-web-view.mjs`. If it is ever empty, one change of the size by a pixel after the page has
  drawn would be the remedy to try.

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
- The longest native frame of 48 ms is probably not one: the counter of that day added pauses of that length ("Text viewer"
  below). It was not measured again.
- One wheel step moves fewer rows in the native app, so the two did not scroll equally far.
- Of the native idle memory about 54 MB are LLVM and 29 MB frame buffers of the software driver.
- The proportional numbers vary between runs with what else shares pages; resident memory counts shared pages of
  Chromium's processes several times. The truth for Electron lies between the two.
- The start is until the first listing is on the screen, with a warm disk cache and window animations off.
- The whole app without GPUI (`text-ui`) takes 5 MB, and 153 MB with the 100,000 entries. The entries are about 25 MB of
  it; the rest is the peak of one JSON answer, which the allocator keeps. The core sends all entries of a local folder at
  once whatever `limit` says. Pages from the core would bring most of it back, for every client. Not changed here.

#### Text viewer

The same container and software drawing, 2026-12-26, the same text of 5 GiB; Electron ran twice with nearly the same result,
the native app once. **Not to be compared with the numbers of Windows.** Proportional memory of all processes:

| What                                             | Native        | Electron                        |
| ------------------------------------------------ | ------------- | ------------------------------- |
| Processes with the text open                     | 2             | 8                               |
| Two panels, no text                              | 174 MB        | 301 MB, before the first folder |
| Text open                                        | 182 MB        | 429 to 432 MB                   |
| After 400 wheel steps                            | 186 MB        | 459 to 462 MB                   |
| After jumps and dragging the scrollbar           | 187 MB        | 525 to 528 MB                   |
| Time between frames with the wheel, median, 95 % | 16.0, 16.0 ms | 16.7, 16.8 ms                   |
| Longest frame with the wheel                     | 16 ms         | 33 ms                           |

The frames of the native app were measured again with a window manager, in one run. The first time it gave 48 ms, and a
frame every 48 ms while nothing happened. Both came from the measurement: it asked for the next frame for ever, and GPUI
draws a window that is not active only at every third tick of 16 ms (`gpui-0.3.0/src/window.rs`,
`inactive_frame_interval`); without a window manager no window is ever active. Now only real frames are counted, and
**an idle window draws none**: 0 frames in 10 s on X11, 0 in 5 s on Wayland, 0.04 s of processor time in 20 s with the core.
Counting 119 matches in the 5 GiB took less than 6 seconds.

#### Image viewer

The same container and software drawing, 2026-12-26, the same pictures, nothing cached; one run of each app. **Not to be
compared with the numbers of Windows.** Proportional memory of all processes:

| What                                             | Native        | Electron      |
| ------------------------------------------------ | ------------- | ------------- |
| Processes with a picture open                    | 3             | 9             |
| The list, before a picture                       | 172 MB        | 381 MB        |
| A picture open, fitted                           | 218 MB        | 462 MB        |
| At 100 %                                         | 323 MB        | 528 MB        |
| 20 pictures further                              | 334 MB        | 625 MB        |
| Closed                                           | 319 MB        | 437 MB        |
| Time between frames while dragging, median, 95 % | 16.0, 16.0 ms | 16.7, 16.7 ms |
| Longest frame while dragging                     | 16 ms         | 67 ms         |

Two pauses of the native run are left out: they are waits of the script before and after the button goes down. The native
app draws only when something changes, so there is no longest frame for stepping: the pauses between the keys are in it.

### Tried on Linux

The owner decided on 2026-12-26: Windows is the first version, and each finished part is tried on Linux as we go.
Tried so far, in a Debian 13 container without a graphics card (Mesa's lavapipe):

| What                                      | Result                                                                                                                                                     |
| ----------------------------------------- | ---------------------------------------------------------------------------------------------------------------------------------------------------------- |
| Build, tests of the native workspace      | all pass                                                                                                                                                   |
| X11 (Xvfb, with and without openbox)      | starts, opens the 5 GiB text, jumps, searches, wraps, closes the viewer and the app                                                                        |
| Wayland (sway without a screen, wtype)    | the same keys and pictures, five runs of five alike; the window closes with exit code 0                                                                    |
| Image viewer, X11 and Wayland             | opens, steps, zooms, closes; dragging on X11 only                                                                                                          |
| Fault found and fixed                     | texts were drawn in the font of the window: GPUI does not know `monospace`, so an installed font is chosen by name                                         |
| Fault found and fixed: two title bars     | our window buttons were drawn even where the system draws its own bar; see below                                                                           |
| Open: a keyboard that was just plugged in | with a new virtual keyboard for each key, some first keys were lost under sway; whether by GPUI, sway or the tool was not looked into                      |
| Pages of plugins, Wayland                 | a PDF in the panel; menu, dialog and jobs over it, clicks on and beside them, wheel, keys, F6, a second page and back, Escape; also with `FDASH_WEB_ABOVE` |
| Pages of plugins, X11 (Xvfb)              | a PDF in the panel, a dialog over it, click, key and wheel                                                                                                 |
| GIF and SVG in the page                   | shown, the GIF moves (2026-12-27); see "Pages below the drawing"                                                                                           |
| Open: the first press after the start     | the first right click of a run under sway was lost once; whether by GPUI, sway or the tool was not looked into                                             |

**Two title bars.** The app asks for a window without the system's bar. The answer is the system's: sway gives a tiled window
its bar anyway and leaves it off a floating one; on X11 GPUI itself falls back to the system's bar where no compositing
manager runs (`gpui_platform_linux-0.3.0/src/linux/x11/window.rs`), as with openbox here. Our fault was that we drew our own
buttons in any case. Now they are drawn only where the system draws none, so a window has them once. Where the system
insists on a bar it stays above our row of tabs, as with other programs that have tabs there. Seen on pictures of openbox and
of sway, tiled and floating; GNOME, KDE and X11 with a compositing manager were not tried.

**What the container cannot show:** real graphics drivers, GNOME and KDE, drag and drop between apps, several monitors,
scaling, input methods. A real Linux computer is needed before a Linux release.

Lines of code without blank lines and comments: `app-model` 14,273, `core-link` 1,004, `gpui-ui` 5,864,
`text-ui` 302, `web-view` 2,118, `web-engine` 1,539, without their tests. For comparison: `web-core` about
11,700, `ui-kit` 6,200, `apps/web` 16,800, with far more features.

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
| Web pages of plugins    | in the app, with WebView2, see "Pages of plugins"                     | in the app, with the WebKitGTK of the system                       |

**Plugins.** A plugin's own web page needs a web view. On Windows it is part of the system, on Linux a package of the distribution. Text and images are drawn natively, and what becomes a described screen needs no web view at all.

**GPUI itself** is before 1.0 and breaks its API between versions; both crates are pinned. The drawing is 5,216 lines, so
an upgrade or another framework touches those and not the model.

## Licences

Every licence in the lock file allows use in an AGPL-3.0-or-later program: GPUI is Apache-2.0, the collation data of ICU
Unicode-3.0, the icons (Lucide) ISC, three crates MPL-2.0. The web view added three crates to
the lock file, all MIT: `webview2-com` 0.39.1 (19 KB), `webview2-com-sys` 0.39.1 (5.8 MB, with Microsoft's loader) and
`webview2-com-macros` 0.8.1 (3 KB); the sizes are those of the downloads. The text viewer uses `unicode-width` 0.2.3 (MIT or
Apache-2.0, 210 KB), which GPUI had brought already. The text field follows GPUI's example `input.rs` (Apache-2.0).
A shipped app would need its notices in `THIRD-PARTY-NOTICES.md`.

## Web view

The owner stays with GPUI (2026-12-26): text and images get native viewers, PDF and the pages of plugins a web view. This
trial asks whether that works on Windows. Code: `crates/web-view` (the web view as a part of a window, nothing of fdash
in it) and an example that is gone since the app itself shows pages ("Pages of plugins" above). What follows was measured with
that example.

**Answer: it works, with one real cost.** The web view is a window of its own above everything GPUI draws, so each menu,
tooltip or dialog over it needs a hole cut into it. The rest is as in the web app: the same built pages, the same frame
protocol and the same sandbox, served by the unchanged core.

### How it is built

- WebView2 through `webview2-com`, in a child window of ours. Not wry: it blocks the window's thread while the browser
  starts and does not offer the keys and the focus this needs. Not `gpui-wry`: a fork of wry, and its own description
  says the web view lies on top of GPUI.
- The app's own page holds `<iframe sandbox="allow-scripts">`, as the web app does. Its address is
  `https://fdash.localhost`, and every request is answered by the app, from the core over the link; nothing listens on
  the network and everything else is refused. A scheme of our own (`fdash:`) does not work: WebView2 lets no sandboxed
  frame (its origin is `null`) fetch from it.
- WebView2 takes an answer only whole. Open or long ranges of a file are therefore cut to 4 MiB; the reader asks again.
- The browser starts with the first page and ends with the last one. All web views of the app share one browser.

### What was tried

Windows 11, WebView2 159.0.4402.78, 2026-12-26, with the pages of the built-in PDF viewer (pdf.js) and text viewer.
**The owner's session was locked and disconnected, so nothing was drawn on a screen.** Keys and mouse were messages posted
to the windows, and pictures came from `PrintWindow`, in which GPUI's part stays black.

| Question                       | Result                                                                                                                                                                                                                          |
| ------------------------------ | ------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| Place and size                 | right after moving and resizing the window, dragging the splitter and a simulated change from 100 to 150 % and back; sharp at 150 %                                                                                             |
| Menu or tooltip over it        | without a hole it is hidden and clicks go to the page; with a hole (`SetWindowRgn`) the page is really cut and the mouse reaches the app                                                                                        |
| Dialog over it                 | a picture of the page can replace it (`CapturePreview`), but took 364 to 404 ms; a hole is there at once                                                                                                                        |
| Tab                            | goes into the page and, past its last element, back into the app                                                                                                                                                                |
| Escape and the page's keys     | come back through the frame protocol, as in the web app                                                                                                                                                                         |
| F6, F10, Alt, Alt+F4           | taken by the app before the page sees them                                                                                                                                                                                      |
| A click beside the page        | the app has to take the focus back itself; GPUI does not                                                                                                                                                                        |
| Frame protocol 2               | `ready`, `init`, `file.url`, `state.save`, `key`, `focus.enter`, `focus.leave`, `theme`                                                                                                                                         |
| Light and dark                 | the page follows; opened dark, no picture was light, at one picture in about 250 ms, so a single light frame is not excluded. In private mode the browser ignored the app's choice and followed Windows: private mode stays off |
| A page that tries to break out | origin `null`; no access to the app's page, storage, top navigation, network, JSON routes of the core or new windows; its messages to the browser's host do not reach the app                                                   |

The PDF viewer of Edge works too, from the core's `fs/content` with `disposition=inline`, but keeps Escape and F3 for
itself, does not follow our look and costs about 90 MB more.

| Cost, private memory                             | Processes | Memory        |
| ------------------------------------------------ | --------- | ------------- |
| App without a page                               | 1         | 41 MB         |
| App while a page is open                         | 1         | 43 MB         |
| Browser before the first page                    | 0         | 0             |
| Browser with the text page                       | 6         | 150 MB        |
| The same, hidden and suspended                   | not noted | 137 MB        |
| Browser with a PDF in the plugin's page          | 6         | 162 to 179 MB |
| Browser with a PDF in Edge's viewer              | 8         | about 270 MB  |
| Browser just after closing, and one second later | 3, then 0 | 76 MB, then 0 |

The app here is the window of the trial, not the app measured above. The core comes on top (2 to 3 MB here). From the key to the loaded page: 204 to 380 ms when the browser has to start,
50 to 115 ms while it runs. So a PDF costs more than the whole native app with 100,000 files, but only while it is open.
A runtime of Windows 11, it is not shipped with us; on older systems without it an installer has to bring it.

### What does not work, and the ways round it

- **Nothing of GPUI can lie above the web view.** Ways round it:
  1. a hole of the size of the popup (tried). Rectangular, with a hard edge and no soft shadow, and it has to move with
     the popup, possibly one frame late;
  2. a window of its own for each menu. No limits on looks; focus, closing and placing have to be handled; not tried;
  3. composition hosting, with the browser as a layer below GPUI. The clean way, but it needs a change in GPUI (its layer
     is created below child windows), a transparent place in its drawing and all input forwarded by us; not tried.
- **Hiding it saves little:** 13 MB of 150. A tab not seen for a while should be closed and opened again at its state.
- **No streaming:** a long file goes in pieces of 4 MiB through memory. Not tried with video.
- **It is code for Windows only,** about 1,000 lines with `unsafe` in one crate. Elsewhere the crate answers that there is
  no web view.

### Linux

Written before the trial that [native-web-view-linux.md](native-web-view-linux.md) tells of, which says what was really found: WebKit in a helper process works under Wayland, with the page as a layer below the window and no holes.
Nothing was built or tried for this section. Child web views of WebKitGTK are X11 only; on Wayland the view needs a GTK window and GTK's
loop beside GPUI's, and GPUI has no GTK. WPE WebKit looks better: its platform API (stable since 2.54) hands over finished
frames, which GPUI could draw as a texture with input forwarded by us; menus over it would then need no holes. Open: whether
GPUI can take such frames without a copy, and distribution: Debian 13 has 2.48, too old, so we would have to ship it. There are reports of
crashes with some NVIDIA cards. Until then a Linux build could open PDF and plugin pages in the browser or the web app.

### Recommendation

**Changed on 2026-12-26:** the child window goes below GPUI's drawing and no holes are cut, see
[native-web-view-windows.md](native-web-view-windows.md). Before that trial:

Go on with WebView2 in a child window. Show PDF with the page of the plugin, not with Edge's viewer: one behaviour with the
web app, its keys and look, less memory. Cut holes for menus, tooltips and dialogs, from one place in the kit. Look at
composition hosting only if the hard edges or a late hole disturb on a real screen.

### Not checked

Tests without a window hold the crate's rules (which addresses load, ranges, headers, places, holes); the rest is as tried
above. Not checked: what a person sees on a screen; a real keyboard and mouse, Shift+Tab, input methods, touch, screen readers; a second
monitor with another scale (only simulated); drop-down lists of a page; a flash of single frames; large PDF files and video;
several web views at once; frame rate of the app while a page is open.

## Next steps of the native app

Each one leaves a usable app.

1. **Look at it on a real screen,** with real keys, mouse and a second monitor. Half an hour with the owner; it
   confirms or changes the choice above. `node apps/desktop-native/tools/try-web-view.mjs` starts the app with invented files in
   a folder of its own below `.test-tmp/`, removed at the end, and says what to look at.
2. **Native text viewer:** done, but for that look.
3. **Native image viewer:** done, but for that look.
4. **Pages of plugins on Windows,** PDF among them: done ("Pages of plugins" above), but for that look.
5. **Merge `proto/pdf-on-wayland`:** done ("Pages below the drawing"), but for that look.

**After that nothing new is written for the native app alone** (owner, 2026-12-26): no logic twice. The text and image viewers become
components of ours that a plugin describes, with one logic in Rust (WebAssembly in the web app) and a thin renderer for each side; then the
rest of the app's logic follows. The trial of it starts with `app-model/src/text/` on a branch of its own. What was planned here
waits for it: described screens that can be edited, "Open with…", conditions of commands and forms of plugins, files in and out, settings,
bookmarks, properties, shipping on Windows, then on Linux.

## Opinion

The owner decided on 2026-12-26 to stay with GPUI for the native app; when it replaces Electron is open. Memory, start
and download are clearly better, and the slice was small because the logic is not in the drawing. What Electron gives for
free (updates, installers, dragging files out, a proven reader and input method support, web pages on Linux) is most of
the remaining work.
