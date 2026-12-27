# Web pages below the drawing of the native app on Windows

A trial of 2026-12-26 on branch `proto/pdf-on-wayland`: can menus, tooltips and dialogs of the native app (GPUI 0.3.0) lie over a
plugin's page on Windows as they do on Linux ([native-web-view-linux.md](native-web-view-linux.md)), without holes cut into the page?
Before it: [gpui-prototype.md](gpui-prototype.md), "Web view".

## Recommendation

**Put the page below, and leave the browser its own window** ("window below" here). GPUI draws above it, so menus have round corners
and soft shadows and a dialog dims the page. Mouse, touch, pen, cursor and keys stay the browser's work. It needs one value
changed in GPUI, for which a change is open upstream.

- Not the holes: hard edges, no shadow, and a click beside a menu goes to the page, so the menu stays open.
- Not the layer without a window (WebView2's composition controller), which was the first plan: it looks and costs the same, but
  we would have to hand on all mouse, touch and pen input (about 330 lines), and more for screen readers and dragging.
- Until a person has seen it on a screen, the holes stay the way back: the same crate does all three.

Confidence: high that the order of the layers and the input are right; medium in how it looks in motion, which nobody has seen.

## The three ways

|                                    | Holes (until now)                          | Window below (`--below-window`)      | Layer below (`--below`)                 |
| ---------------------------------- | ------------------------------------------ | ------------------------------------ | --------------------------------------- |
| The page is                        | a child window above GPUI                  | the same child window, below GPUI    | a layer of DirectComposition below GPUI |
| Menu, tooltip, dialog              | a rectangle cut out; a picture for dialogs | any shape and shadow, nothing to cut | the same                                |
| A click beside an open menu        | goes to the page                           | closes the menu                      | closes the menu                         |
| Mouse, wheel, cursor               | the browser's                              | the browser's                        | handed on by us                         |
| Touch and pen                      | the browser's                              | the browser's                        | handed on by us                         |
| Screen readers, dragging in a page | the browser's                              | the browser's                        | our work, not done                      |
| Keys                               | the browser's, ours caught                 | the same                             | the same                                |
| Change in GPUI                     | none                                       | one value                            | the same value                          |
| Text drawn by GPUI in that window  | smoothed in colour (ClearType)             | smoothed in grey                     | smoothed in grey                        |
| Code beyond the holes              | none                                       | about 120 lines                      | about 470 lines                         |

How it works: GPUI's window is transparent in the place of the page, and its drawing lies above child windows. While a menu or a
dialog is open the app calls `take_mouse(false)`: the page's window is disabled, and Windows gives its mouse to the app. A tooltip
needs nothing. Below the page lies a layer in the colour of the theme (`ground.rs`), or the desktop would be seen until the browser draws.

## The change in GPUI

`CreateTargetForHwnd(hwnd, false)` becomes `true` in `gpui_renderer_d3d11`, one call. Here it depends on the variable
`FDASH_WEB_ABOVE` (the old order when it is set), so that the fallback runs with the same build.

- **Form:** a copy of that one crate as published in `apps/desktop-native/vendor/gpui_renderer_d3d11` (Apache-2.0, 166 KB, 5 source
  files) and a `[patch.crates-io]` entry. No fork of GPUI and no other crate.
- **Upstream:** [gpui 911](https://github.com/zed-industries/gpui/pull/911) (opened 2026-12-21, no review yet) makes exactly this change, always on.
  [zed 66676](https://github.com/zed-industries/zed/pull/66676) (opened 2026-11-07) makes it an option of the window. The value was `true` until
  [zed 66368](https://github.com/zed-industries/zed/pull/66368) (2026-11-02), so it can change again; the option is what we would want.
- **Cost at each update of GPUI:** copy the crate of the new version, change the call again, look whether upstream has it. Minutes, as
  long as the file is alike. **A trap:** when the versions differ, cargo only warns that the patch is not used, and every menu over a page
  is hidden. `apps/desktop-native/tools/check.mjs` fails then: the lock file must have this crate without a `source` and with GPUI's version.

## What was tried

Windows 11, WebView2 with the PDF and text pages of the built-in plugins, the unchanged core. **The owner's session was disconnected, so
nothing reached a screen.** Windows Graphics Capture gave no picture in four seconds. `PrintWindow` shows the browser's part, in its true place, and leaves
GPUI's part black; GPUI's drawing was read from GPUI itself (key P of the trial). The pictures of the report are these two **put together by us**. That Windows
puts them together in the same way was tried on its own: in a window like GPUI's, a half transparent layer of the window was blended
over a layer of a child window (`PrintWindow`, exact colours).

| Question                                  | Window below                                                 | Layer below                                                           |
| ----------------------------------------- | ------------------------------------------------------------ | --------------------------------------------------------------------- |
| PDF and text page, right place            | yes                                                          | yes                                                                   |
| Menu and dialog over a loaded PDF         | round, soft shadow, page dimmed                              | the same                                                              |
| Click on an item over the page, beside it | reaches the item; closes the menu                            | the same                                                              |
| Splitter, window size                     | right afterwards                                             | right afterwards                                                      |
| 100 to 150 % and back, simulated          | right and sharp                                              | right and sharp                                                       |
| Light and dark                            | follows                                                      | follows                                                               |
| Wheel, click, focus by click              | yes                                                          | yes                                                                   |
| Touch                                     | not tried, the browser's own                                 | an invented finger scrolled the PDF; real messages of touch not tried |
| Pen                                       | not tried, the browser's own                                 | not tried                                                             |
| Typing                                    | `Příliš žluťoučký kůň ñ 漢 €`                                | the same                                                              |
| Tab in, on and out forwards               | yes                                                          | yes                                                                   |
| F6, F10, Escape in the page               | reach the app                                                | reach the app                                                         |
| Page, graphics or browser process killed  | the app goes on; R, nothing, or opening again brings it back | the same                                                              |
| Closed page, closed window                | no process left                                              | no process left                                                       |

Input was messages posted to the windows of the trial. Ending the app without closing its page leaves the browser's processes for up to about 40 seconds in
all three ways; closed first, they were gone in 1 to 10 seconds. The app must do that before it ends; the trial does now.

### Costs

Three runs each, release build, page of 654 x 696, private memory, other builds on the same computer.

| What                                     | Holes           | Window below    | Layer below     |
| ---------------------------------------- | --------------- | --------------- | --------------- |
| App with a PDF                           | 48 MB           | 47 to 48 MB     | 47 MB           |
| Browser with a PDF, 7 processes          | 184 to 210 MB   | 207 to 215 MB   | 198 to 217 MB   |
| The same after scrolling for 5 seconds   | 353 to 363 MB   | 359 to 369 MB   | 357 to 365 MB   |
| CPU of the app in these 5 seconds        | 16 to 47 ms     | 15 to 48 ms     | 31 to 63 ms     |
| CPU of the browser in these 5 seconds    | 1.2 to 2.5 s    | 1.1 to 1.8 s    | 1.1 to 1.6 s    |
| Key to loaded page, browser has to start | 402 to 1,942 ms | 281 to 1,227 ms | 600 to 1,642 ms |
| Key to loaded page, browser runs         | 198 to 387 ms   | 172 to 324 ms   | 209 to 380 ms   |

**No difference beyond the noise.** The times are worse than the 204 to 380 ms measured on a quieter machine and say only that no way is slower than another by much.
Without a screen the browser may draw less than it would, so the CPU is good for comparing only.

## What it costs, and what is not known

- **Grey instead of coloured smoothing** of all text GPUI draws in a transparent window: counted, 24,282 coloured pixels in the
  trial's left column with holes and none below. GPUI can change a window's background while it runs, so only windows that show a page would need it; not
  tried, and the text would then change its look when a page opens.
- **Moving edges.** Page and app are drawn by two programs. While the splitter or the window's edge is dragged a strip of the desktop
  could be seen for a frame, where with holes GPUI's own ground is. Needs a person at a screen.
- After a real fault of the graphics card a resting page of WebView2 in a child window stayed empty until it was resized, says the author of zed 66368. Not tried.

**Not checked:** anything on a real screen (flashes, smoothness, frame times), real mouse, keyboard, touch and pen, Shift+Tab, the cursor's shape, input
methods, screen readers, dragging, drop-down lists of a page, a second monitor, several pages in one window, video.

## The guard against an engine that never asks

One of about 250 openings on Linux stayed empty without an error. The trial now starts a new engine when the first request does not come within 5 seconds, and gives up
after two new ones (`web_area/guard.rs`). Key 6 leaves out the first loading: the page was there 5.3 seconds after the key, with both ways on Windows. The
guard was built on Linux but not run there, and the fault itself was not seen again.

## In the app

Since 2026-12-26 the native app does it this way, see [gpui-prototype.md](gpui-prototype.md), "Pages below the drawing". The
example of this trial is gone. The layer without a window is still in `crates/web-view` (`is_layer`), used by nobody; it goes once a
person has seen the page below on a real screen.

    node apps/desktop-native/tools/try-web-view.mjs            # the page below
    node apps/desktop-native/tools/try-web-view.mjs --above    # holes, the fallback
