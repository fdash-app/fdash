# Web pages in the native app on Linux

A trial of 2026-12-26 on branch `proto/pdf-on-wayland`: can the native app (GPUI 0.3.0) show a plugin's page inside its
window under Wayland, and how should it show PDF? The Windows side is in [gpui-prototype.md](gpui-prototype.md), "Web view".

## Recommendation

1. **Pages of plugins, PDF included: WebKit without a window, in a helper process of ours.** It works. The unchanged core,
   text viewer page and PDF viewer page run in the GPUI window, and menus with soft shadows lie over the page without holes.
2. **Engine: the WebKitGTK of the distribution** (`webkit2gtk-4.1`). Debian, Ubuntu, Fedora and Arch have it, and Debian
   and Ubuntu update it for security. We ship no engine. WPE WebKit is the second build of the same helper, for systems
   that have it: better at 150 %, but Ubuntu and Fedora have no package and Debian does not patch the one of its stable release.
3. **On the screen: a layer below the window** (a Wayland subsurface), with "GPUI draws the picture" as the way for
   compositors or sessions where that fails.
4. **Windows stays with WebView2,** and gets the page below the window with one small change in GPUI
   ([native-web-view-windows.md](native-web-view-windows.md)).
5. **PDF by a library of ours: not now.** Possible and light, but a second PDF viewer to keep.

Confidence: high that it works and in the choice of WebKit (seen on Debian sid and on a stock Ubuntu 24.04); medium in the
layer below as the default, because no real graphics card, GNOME or KDE session was seen; medium in WebKitGTK for the long run,
because its windowless way needs GTK 3 (see "Risks"). A look on a real Linux desktop is the next step, before more code.

## How it works

    fdash (GPUI) --- Unix socket ---> fdash-web-engine --- WebKit's own processes (page in bubblewrap, network)
        ^  input, answers of the core        |
        +--- shared memory, 3 pictures <-----+

- `crates/web-engine`: the messages, the link, and the program with the engine in it. Only what draws and takes
  input depends on the engine: `engine/wpe` or `engine/gtk` (features `wpe`, `gtk`). The app links no engine and starts without one.
- `crates/web-view`: the same `WebView` as on Windows. The app forwards mouse, wheel, keys and typed text.
- Pages come from `fdash://app`, a scheme whose every request the app answers from the core. Nothing listens on the
  network. The plugin's page is in `<iframe sandbox="allow-scripts">`, as in the web app. The script between frame and
  app runs in a script world of its own, which no page can reach.
- WebKit draws the next picture only when the last one was shown, so a slow window does not pile up pictures.
- WPE gives its pictures through its platform API (stable since 2.54). WebKitGTK gives them through an offscreen window
  of GTK 3: the compositor saw no window of it.

Two ways to the screen, both built. The app takes the second where it can and the first otherwise, or when `FDASH_WEB_ABOVE` is set:

|                                  | GPUI draws the picture                            | Layer below the window                                 |
| -------------------------------- | ------------------------------------------------- | ------------------------------------------------------ |
| Menu, shadow, dialog over it     | yes                                               | yes: GPUI's window is transparent there and lies above |
| Copies of a picture              | engine to shared memory, to an image, to the card | engine to shared memory; the compositor reads it       |
| GPUI draws for each new picture  | the whole window                                  | nothing                                                |
| The app's CPU while scrolling    | 48 to 50 % of a core                              | 3 to 4 %                                               |
| The app's own memory with a page | 132 to 138 MB                                     | 97 to 99 MB                                            |
| Change in GPUI                   | none                                              | none                                                   |
| Where                            | Wayland and X11, tried                            | Wayland only                                           |

GPUI 0.3.0 on Linux offers no way to draw a texture of someone else (`paint_surface` is for Apple only), so the first way
always copies. In the second one, pictures could stay on the graphics card (DMA-BUF) with no change in GPUI.

## What was tried

Debian sid and Ubuntu 24.04 in containers without a graphics card: everything was drawn by the processor. Sway 1.12 (Debian)
and 1.9 (Ubuntu), without a screen, with a virtual mouse and keyboard; pictures were taken from the compositor.

| Question                       | WPE 2.54.6                                                                                       | WebKitGTK 2.54.6 (Debian), 2.52.6 (Ubuntu)                 |
| ------------------------------ | ------------------------------------------------------------------------------------------------ | ---------------------------------------------------------- |
| Text page, PDF page            | yes, right place                                                                                 | yes, right place                                           |
| Splitter, window size          | follows; the old picture stands, cut or with ground beside it, until the new one is there        | splitter and window size not tried on their own            |
| 150 %                          | sharp, PDF too                                                                                   | text sharp, **PDF blurred**: GTK 3 knows whole scales only |
| Wheel, selecting text          | yes                                                                                              | yes                                                        |
| Typing                         | `Příliš ěščř ñ ß 漢 €`; Czech layout with dead keys                                              | Czech layout with dead keys                                |
| Tab in, on, out at both ends   | yes; two stops of ours beside the frame tell the end, as WPE does not                            | in, back and round the buttons; leaving forwards           |
| Escape, F3; F6, F10, Alt       | the page hands back its keys; the app takes its own before the page                              | F6; Escape closes the page's search                        |
| Menu, dialog over the page     | rounded, soft shadow, no hole                                                                    | menu: the same                                             |
| Light and dark                 | follows; opened dark: 30 pictures of the screen in a row, none light before the paper of the PDF | follows                                                    |
| The page's process killed      | the app goes on, the last picture stays, R loads it again                                        | not tried                                                  |
| The engine killed              | the app goes on, opening again works                                                             | not tried                                                  |
| Closed                         | no process left                                                                                  | no process left                                            |
| A page that wants to break out | see "Isolation"                                                                                  | the same results                                           |

Mutter 51 (GNOME) and KWin 6.7.4 (KDE), without a screen, ran the WPE build both ways: page loaded, no protocol error. No
picture of them could be taken, so nobody saw it there.

**A fault seen once.** In about 250 openings one page stayed empty: the engine said it was ready and never asked for the page. It
was the first page after a start, with the layer below the window. 180 openings made to repeat it did not. The cause is unknown. The trial
has a guard since: no request within 5 seconds, then a new engine ([native-web-view-windows.md](native-web-view-windows.md)).

### Costs

Release build, page of 870 x 736, WPE unless said otherwise. Proportional memory (`Pss`). Times and CPU are those of
drawing by the processor, with other builds running on the same computer, and say nothing about one with a graphics card.

| What                                             | WPE                | WebKitGTK          |
| ------------------------------------------------ | ------------------ | ------------------ |
| Helper process                                   | 32 to 34 MB        | 104 MB             |
| WebKit's network process                         | 20 MB              | 22 MB              |
| WebKit's page process, text / PDF / scrolled PDF | 240 / 279 / 342 MB | 228 / 281 / 338 MB |
| Two `bwrap`                                      | under 1 MB         | under 1 MB         |
| Processes with a page, without the app and core  | 5                  | 5                  |
| Key to loaded page, first / later                | 203 / 125 ms       | 503 / 234 ms       |
| Copying one picture into shared memory           | 0.11 to 0.19 ms    | 0.08 to 0.1 ms     |
| Pictures in a second while scrolling             | 34 to 45           | 45 to 49           |
| Pictures of a page at rest                       | 0                  | not counted        |

The trial's window alone takes 173 MB here, most likely because of the software driver of the graphics card (41 MB on Windows). After closing a
page all of WebKit's memory is back; the window keeps 4 to 24 MB more than before. A page costs about twice the 150 to
180 MB of WebView2 on Windows, measured there as private memory and with a graphics card, so this is only an order of size.

### Isolation

A page without any policy tried, inside the frame's sandbox: the app's page, storage, `fetch` to the network, a picture and
a WebSocket from the network, a local file, a JSON route of the core, a new window, the top address, WebRTC and the line
between app and engine. All were refused with both engines. WebRTC does not exist (switched off). What holds it:

- the sandbox of the frame (origin `null`) and a content policy of ours for everything that brings none;
- only `fdash://app` can be opened, and the app answers only what a page may have;
- no network: what would still go out goes to a proxy that does not exist;
- WebKit's own sandbox: the page's process runs in bubblewrap. WPE does it by itself; WebKitGTK had to be told.

The network process runs outside of bubblewrap and has the computer's network, so "no network" rests on the settings above and not on the system.

## The engines compared

| Engine                                | On Wayland without a window | Size                                           | In distributions                                                                           | Security updates                                                       | Verdict              |
| ------------------------------------- | --------------------------- | ---------------------------------------------- | ------------------------------------------------------------------------------------------ | ---------------------------------------------------------------------- | -------------------- |
| WebKitGTK 4.1 (LGPL, BSD)             | yes, through GTK 3; tried   | not shipped; package 25 MB                     | Debian 13, Ubuntu 24.04 and 26.04, Fedora 43 to 45, Arch                                   | Debian 13 has 2.54.5 through its security archive; Ubuntu 24.04 2.52.6 | **first choice**     |
| WPE WebKit 2.54 (LGPL, BSD)           | yes, made for it; tried     | package 32 MB; a runtime made by others 114 MB | Arch, openSUSE Tumbleweed, Debian 14; Debian 13 has 2.48 (too old); not Ubuntu, not Fedora | Debian 13: open holes marked "no DSA, ignored"; shipped by us: we      | second build         |
| CEF 150 (BSD)                         | yes, off-screen; not tried  | 246 MB (Linux), 132 MB (Windows), compressed   | no                                                                                         | we, with every Chromium release                                        | only if WebKit fails |
| Servo 0.9 (MPL-2.0)                   | yes; tried without our app  | 50 MB compressed                               | no                                                                                         | we; its API breaks monthly                                             | not yet              |
| Child window of wry or `gpui-webview` | X11 only                    | none                                           | uses WebKitGTK                                                                             | as WebKitGTK                                                           | no                   |

- **Servo:** the frame's sandbox works and pdf.js 6.5.438 draws, but not in a worker started from a blob in a frame without an origin, and the
  fonts inside the PDF come out as boxes. So neither of our needs is met.
- **CEF** is a whole Chromium for one viewer: bigger than the rest of the app many times over, and we would have to
  release for each of its holes. By source it gives pictures and DMA-BUFs off-screen; nothing was built.
- Sources, 2026-12-26: versions in distributions from [Repology](https://repology.org/project/webkitgtk/versions) and
  [for WPE](https://repology.org/project/wpewebkit/versions), Debian's security state from its
  [tracker](https://security-tracker.debian.org/tracker/source-package/wpewebkit), CEF from its
  [builds](https://cef-builds.spotifycdn.com/index.html), Servo from its [releases](https://github.com/servo/servo/releases).
- Sizes in distributions leave out what the package needs in turn; most desktops have WebKitGTK already.

**To install** (names of the packages with WebKitGTK): Debian and Ubuntu `libwebkit2gtk-4.1-0`, Fedora `webkit2gtk4.1`, Arch
`webkit2gtk-4.1`. Only the Debian and Ubuntu ones were installed. Without it the app starts and says that pages need it.

### Work of others

Read, not copied: [faustian, pull request 160](https://github.com/denizgolbas/faustian/pull/160) (MIT; WPE's older way, copied
into GPUI images), [AwAUI, pull request 116](https://github.com/AwAUI/AwAUI/pull/116) (MIT; WPE 2.54 on a subsurface with
DMA-BUF, 60 to 158 pictures a second on real screens under sway), [a fork of Zed](https://github.com/maddada/zed/pull/13) (draws the DMA-BUFs of CEF, with a change in GPUI),
`waterui-browser-wpe` 0.6.0 with [its runtimes of WPE](https://github.com/water-rs/browsers), and Kumo (GPL-3.0, a
browser with WPE and Servo). The second one is the evidence that the layer below stays smooth on real hardware.

## Windows

Tried afterwards: [native-web-view-windows.md](native-web-view-windows.md). It found a simpler way than the one below, with the browser's own window
under GPUI's drawing and no input to hand on. What follows was written before.

**How much could be shared:** the interface of the crate, the idea of a layer below, the relay page, the forwarding of the
mouse, and menus without holes. Not shared: the engine and the code of the layer. Keys differ too: with composition
hosting WebView2 takes the keyboard itself once it has the focus, so only mouse, wheel and touch are forwarded, and the
app's keys are caught as today.

**What GPUI would need:**

- Linux: **nothing.** A transparent window (`WindowBackgroundAppearance::Transparent`) and its handles are enough; both exist.
- Windows: **one change.** A window has two places for DirectComposition, below and above its child windows, one each. GPUI
  takes the lower one (`CreateTargetForHwnd(hwnd, false)` in `gpui_renderer_d3d11`, `directx_renderer.rs`), so nothing can be
  put below it. With `true` GPUI's drawing moves to the upper place and the lower one is free for WebView2's layer, through
  `CreateCoreWebView2CompositionController` and a target of our own. GPUI already clears a transparent window to nothing and
  its picture already has transparency. GPUI would need it as an option, or we a patched copy.

So it is not the same change: Linux needs none, Windows a value in one call. Read in the source and in Microsoft's
documentation ([CreateTargetForHwnd](https://learn.microsoft.com/en-us/windows/win32/api/dcomp/nf-dcomp-idcompositiondevice-createtargetforhwnd),
[hosting](https://learn.microsoft.com/en-us/microsoft-edge/webview2/concepts/windowed-vs-visual-hosting)); not tried. Two
layers of two owners can be a frame apart while the window is resized, on both systems.

WebKit instead of WebView2 on Windows makes no sense: WPE is for Linux, and WebView2 is there and updated by the system. The
trial with holes still builds; its behaviour on Windows was not tried again after this change.

## PDF drawn by a library (way A)

A process of our own draws pages into shared memory, GPUI shows them. The same helper link would serve. MuPDF (AGPL) and
Poppler (GPL) are out: ADR-0030 keeps other licences possible for us. Two are left:

|                               | PDFium (Chromium's)                                                                   | hayro 0.10.0                          |
| ----------------------------- | ------------------------------------------------------------------------------------- | ------------------------------------- |
| Licence                       | BSD-3-Clause and Apache-2.0; `pdfium-render` 0.9.8 is MIT or Apache-2.0               | Apache-2.0 or MIT                     |
| Origin, download              | binaries of `bblanchon/pdfium-binaries`, a volunteer, weekly; 4.1 MB, 8.3 MB unpacked | crates.io; no binary                  |
| Language                      | C++                                                                                   | Rust without `unsafe` in its own code |
| Text, search, links, forms    | all                                                                                   | drawing only; text would be our work  |
| First page of 12 / of 1,000   | 45 / 66 ms                                                                            | 10 / 36 ms                            |
| Median page, report           | 6.8 ms                                                                                | 2.6 ms                                |
| Scans: JPEG / fax / JPEG 2000 | 43 / 31 / 50 ms                                                                       | 22 / 9 / 51 ms                        |
| Memory of the process         | 29 to 69 MB                                                                           | 24 to 56 MB                           |
| Cut-off file                  | refused                                                                               | opened, 12 pages                      |
| Hostile nested file           | hung; killed after 20 s                                                               | crashed or hung; stopped after 20 s   |

13 invented files, up to 30 pages each, 1,200 pixels wide, drawn by the processor in both cases; PDFium's times include turning
its picture to RGBA. The pages looked alike, but for the fonts put in place of unknown ones. Both must run in a process that
can be killed; our workers have what that needs.

**Compared with the page:** a tenth of the memory and no engine to install. But the plugin's page exists, is the same on the
web, on Windows and on Linux, and once WebKit is there for other plugins, PDF costs nothing extra. A library means a second viewer with zoom, search,
selection, links and keys, drawn by us. **Take it only if Linux without WebKit must open PDF, or if 300 MB for a
PDF is too much;** then PDFium, because of text and search, and on both systems at once. Not on Windows alone: WebView2 does it there.
No example was built.

## Risks

- **GTK 3.** The windowless way of WebKitGTK is `GtkOffscreenWindow`, which GTK 4 does not have. When a distribution drops
  `webkit2gtk-4.1`, WPE has to be there or be shipped by us (114 MB, and its updates are our duty). Whether one has announced it was
  not checked. The helper has both builds, so the app would not change.
- **PDF at 150 % with WebKitGTK is blurred.** The page would have to be told the scale by us and draw its canvas for it, or be drawn
  at 200 % and made smaller by the compositor. Neither was tried.
- **Input methods** (Chinese, Japanese): what is being composed is not shown in the page; only the result would come. Not tried.
- **No graphics card:** without a graphics card WebKit takes a core while it scrolls.

## Not checked, and what a container cannot show

A real graphics card and its drivers (NVIDIA above all), DMA-BUF (there is no card here), smoothness; a GNOME or KDE session
with a person before it; scales of real screens, several of them, moving between them; X11 sessions (GPUI draws the picture there;
the layer below is Wayland only); touch, touchpad with inertia, drag and drop, clipboard between page and app, drop-down lists and the
context menu of a page, screen readers, input methods, printing, video; Fedora and Arch themselves; the mouse cursor's shape with WebKitGTK
(GTK hides its name); several pages at once; packages of ours (Flatpak: bubblewrap inside its sandbox is a question of its own).

GPUI panicked under two odd compositors, both not usual on desktops: one without any input device (Weston without a
screen), and after a virtual keyboard without a layout (`wayland/client.rs`, an `unwrap`).

## Run it

On a Linux desktop with Rust, Node, pnpm and the development packages of WebKitGTK (Debian: `libwebkit2gtk-4.1-dev`), or of WPE
(`libwpewebkit-2.0-dev`, 2.54):

    node apps/desktop-native/tools/try-web-view.mjs            # WebKitGTK, the layer below the window
    node apps/desktop-native/tools/try-web-view.mjs --above    # GPUI draws the picture
    node apps/desktop-native/tools/try-web-view.mjs --wpe      # WPE WebKit instead

It says what to look at; the files are invented and live below `.test-tmp/`. The example this trial was made with is gone: since
2026-12-26 the native app itself shows pages this way, see [gpui-prototype.md](gpui-prototype.md), "Pages below the drawing".

## New third-party code

On this branch only, from crates.io, all exact versions: `wpe-webkit`, `wpe-platform`, `wpe-jsc` 2.54.3, `webkit2gtk` 3.1.0,
`gtk` 0.19.0, `gio` and `glib` 0.22.11, `soup3` 0.9.0 (MIT, the `wpe-` ones also Apache-2.0), `rustix` 1.1.7 (Apache-2.0 or MIT), `wayland-client` 0.31.15,
`wayland-backend` 0.3.17, `wayland-protocols` 0.32.13 (MIT), `image` 0.25.10 and `smallvec` 1.16.7 (MIT or Apache-2.0); GPUI
brings the last six already. The largest download is `soup3` with 3.6 MB, all others are below 0.5 MB. The helper is 0.5 MB without its libraries.
