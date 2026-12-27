# ADR-0054: The app logic of native UIs in one Rust crate

- **Status:** Proposed. A prototype exists (`apps/desktop-native/`, [gpui-prototype.md](../progress/gpui-prototype.md));
  replacing the Electron app is not decided by it.
- **Date:** 2026-12-26

## Context

The owner wants to know whether a native desktop app in GPUI can replace the Electron app, above all for speed and
memory, and expects a phone app later, perhaps in another framework. The logic of the user interface (tabs, cursor,
marks, sorting, commands, keys, jobs, dialogs) lives in `packages/web-core` in TypeScript, which a native app cannot call.
The drawing has to stay small and replaceable without making it hard to read.

## Decision

1. The logic of native user interfaces is one Rust crate without a framework, files, clock or threads. Events go in,
   effects and plain view models come out (`App::handle`, `view`). A drawing decides nothing a second drawing would
   have to decide too.
2. The core stays a process of its own and is reached over the link the Electron app uses.
3. What is data comes from one source, exported from the web app: commands, keymap, menus, texts, theme and icons. Rules
   that exist in both languages are held together by vectors made from web-core.
4. The aim is one implementation: when a native app is going to ship, the web app takes the crate as WebAssembly part by
   part and web-core shrinks. Two implementations are a state to pass through, not to stay in.
5. The prototype has a Cargo workspace of its own, and nothing that ships depends on it.
6. Components are our own small kit on `gpui`; `gpui-component` is not used.
7. The native desktop app stays with GPUI (owner, 2026-12-26). Text and images get native viewers. A PDF and the pages of
   plugins are shown in a web view, in the same sandboxed frame and over the same protocol as in the web app, served by
   the core through the app and not over the network.
8. The web view is a crate of its own that knows nothing of fdash. On Windows it is WebView2 in a child window, started
   with the first page and ended with the last. GPUI draws above that window, with a copy of its renderer in which one value is changed
   (`vendor/gpui_renderer_d3d11`), so menus and dialogs lie over a page. Holes cut into the page stay as the fallback.
9. Windows is the first version (owner, 2026-12-26). Every finished part is also built, tested and started on Linux as we
   go, in a container without a graphics card, so that faults do not pile up. A small fault that only Linux has is fixed
   at once, a larger one is written down with what a user would see. A plugin's page on Linux is drawn by the WebKitGTK 4.1 of
   the distribution in a helper process and shown as a layer below the window, with WPE WebKit as a second build. On X11 the app draws its pictures.
10. The native image viewer shows only the renditions the core makes (ADR-0034). The app brings no image decoder beyond
    those GPUI has already.

11. The host's side of a plugin's page (the frame protocol) is in the app model and knows no browser. It is held to the web
    app's host by cases played through both.

## Alternatives considered

- **A Rust port beside web-core for good.** Every rule and every fix twice.
- **web-core in an embedded JavaScript engine.** One implementation at once, but QuickJS has no `Intl`, needed about
  three times as long as V8 for the same folder, and puts a serialised border inside the app, on a phone as well.
- **Only shared data and vectors.** The way it starts; alone it leaves the rules twice.
- **`CoreApi` inside the app's process.** Saves one process and JSON, loses the isolation from hanging disks and driver
  crashes. Possible later behind the same port.
- **`gpui-component`.** Has nearly all controls, but its base brings Markdown, HTML and editor crates; six controls were
  enough. To be looked at again when forms of plugins must be edited.

- **wry or `gpui-wry` for the web view.** Less code of ours, but wry blocks the window's thread while the browser starts
  and hides the keys and focus we need; the other is a fork of it.
- **WebView2 as a layer below GPUI (composition hosting).** Needs no holes, but a change in GPUI and all input forwarded.
  To be looked at if holes are not good enough on a real screen.
- **The PDF viewer of Edge.** Keeps keys for itself, looks different from the web app and needs about 90 MB more.

## Consequences

- Another framework or a phone app is a new drawing: about 5,200 lines in GPUI, 300 as text.
- The crate runs in tests without a window, and compiles to WebAssembly without imports (0.67 MB compressed).
- While both exist, a change of a rule in web-core needs the same change in the crate; the vectors show only what they
  cover.
- An open page costs a browser: 6 processes and 150 to 180 MB on Windows, given back when it closes. Described screens
  (ADR-0050) cost none and stay the better way for plugins.
- The copy of GPUI's renderer has to be made again at every update of GPUI, until GPUI has the option itself; the check of the
  native workspace fails when it is forgotten.
- While a page is shown the window is transparent, and all its text is smoothed in grey instead of in colour.
- On Linux pages need the distribution's `webkit2gtk-4.1`; without it the app runs and says so.
- Image formats without a rendition (GIF, BMP, AVIF, SVG, ICO) open in the image viewer's page and so cost a browser, until
  the core's plugin `renditions` makes renditions of them. Nothing is sharper than the largest rendition, 2,048 pixels.
- Pages of plugins were built into the app without a screen; a look on a real one comes before a release.
- The container shows that the app builds, starts, draws and takes keys on X11 and Wayland. It does not show real graphics
  drivers, GNOME and KDE, drag and drop between apps, several monitors, scaling or input methods: a real Linux computer
  is needed before a Linux release.
- Updates, installers, tray, and dragging and copying files to other programs have to be built before Electron can go.
