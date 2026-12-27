# One logic for images: looked at, and not worth it now

On paper only, 2026-12-27; nothing is built. The rule is that of
[ADR-0058](../adr/0058-one-logic-for-the-web-and-the-native-app.md): shared is what needs no layout, and each renderer decodes, draws, scrolls and follows
fingers. Texts were done this way first ([shared-viewer-logic.md](shared-viewer-logic.md)).

**Recommendation: leave the two image viewers as they are,** hold the few rules they share by vectors, as today, and let both apps need fewer
ways to show a picture instead (see "What to do instead"). This would change point 7 of ADR-0058, which says that images follow after texts.

## What there is today

Lines without blanks, comments and tests, on `9cd1b94e`.

| Kind of code                                                     | Web (plugin page)                                                  | Native app                                                             |
| ---------------------------------------------------------------- | ------------------------------------------------------------------ | ---------------------------------------------------------------------- |
| Pure rules: sizes to ask for, zoom steps and limits, next images | 220 (`zoom`, `sources`, `siblings`, `image-steps`)                 | 212 (`fit`, `sources`, `siblings`, `zoom`)                             |
| Loading, neighbours ahead, stepping                              | 533 (`picture`, `viewer`, `rendition-store`), with the page        | 520 (`loading`, `viewer`, `answers`)                                   |
| Header, texts, keys, moving                                      | in `main` and the page                                             | 311 (`show`, `viewer_acts`, `mod`)                                     |
| Only of this platform                                            | 297 (`main`, `gestures`, `original-url`, `decoded`, `placeholder`) | 229 to connect it to the app and the core, 326 of drawing and decoding |
| **Together**                                                     | **1,050**                                                          | **1,598**                                                              |

The web also has 43 lines in `contracts` (`rendition-fit.ts`) and 23 in `web-core` (`fitted-rendition.ts`): fdash asks for the first rendition while the
page still loads, by the same rule as the page.

Turning an image exists on neither side.

## What would be shared, and what not

| Shared (needs no layout)                                                                               | Of each renderer                                  |
| ------------------------------------------------------------------------------------------------------ | ------------------------------------------------- |
| which image is shown; next, previous, first, last; which neighbours to read ahead                      | decoding, and saying the size of what was decoded |
| which rendition is asked for, asked again, renewed; when a sharper one is needed; when the file itself | reading the file itself, an SVG as a picture      |
| zoom steps and limits, "Fit" and "Actual size", the zoom kept with the tab                             | where the picture stands, scrolling, dragging     |
| what the header, the buttons and a failure say; the keys                                               | two fingers, a swipe, the blurred placeholder     |

The boundary would be small: from the renderer the size of the stage and its pixel ratio, a decoded size, a key, a button; from the logic
what to read, what to decode, the scale, the header.

## What it would cost and save

An estimate, not a measurement.

| Part                 | Today     | After                                                                       |
| -------------------- | --------- | --------------------------------------------------------------------------- |
| Shared, in Rust      |           | 900 to 1,000: the native logic, and the file itself, which it does not know |
| Web                  | 1,050     | 500 to 550                                                                  |
| WebAssembly boundary |           | 250 to 300; texts needed 463                                                |
| Native only          | 1,598     | 650 to 700                                                                  |
| **Together**         | **2,648** | **2,300 to 2,550**                                                          |

- **At best about 350 lines fewer, perhaps 100.** The earlier estimate (600 to 700 lines shared) left out most of the loading.
- `rendition-fit.ts` stays in TypeScript whatever happens: fdash uses it before any module is there. That rule would remain in two languages.
- The page gets a module to load, some tens of KB (not measured; that of texts has 87.8 KB with gzip), and the
  `Content-Security-Policy` of plugin pages (`script-src 'self'`) would have to allow WebAssembly.
- **Loading is where the two really differ.** The browser is given an address, and it reads, decodes, caches and cancels. The native app does each
  step itself. A shared state machine has to tell the browser steps that it does alone today. This is new code between the two, in the
  very part where faults are hard to find.

For texts it paid because search, numbers, encodings and following a file are long rules without a counterpart in the browser. For images the
browser does most of the work, and the rules left are about 200 lines of sums.

## GIF and SVG: a third viewer

The core makes no renditions of GIF, BMP, AVIF, SVG and ICO. The web app gives the file to the browser. The native app has no decoder for them that
may be added (no new codecs), so it opens the plugin's page.

- **The page cannot go** as long as this is so. If the web app drew images in the panel by the shared logic, there would be three: the web renderer, the
  native one, and the page for the native app's sake. That is worse than two.
- Sharing would therefore have to happen inside the page: the module in the frame of the plugin, together with the same page in the native app.
  It works on paper, but the plugin page is then built from Rust, and its code belongs to the plugin no more.
- With renditions of the still formats by the core's plugin `renditions`, the native app needs the page only for what moves (GIF) and for drawings
  without a size of their own (SVG). Both are better in a browser: it plays the one and keeps the other sharp at every zoom.

So the division for images is by format first: a photo is a rendition in a native viewer, a moving picture or a drawing is a page. That is what
the native app does today.

## What to do instead

In this order, each on its own.

1. **Keep the vectors.** Sizes, zoom steps and limits, when to ask again or for a sharper one, the size known afterwards, which names are images and
   the steps through them are exported from the plugin's own code (`tools/image-vectors.mjs`); a change on one side fails the check of the other.
2. **Export the texts and keys** of the buttons and failures as `texts.json` is, when one of them changes next. They are typed twice today, and no test
   compares them. About 40 lines of tool, nothing at run time.
3. **Renditions of BMP, AVIF and ICO** in the plugin `renditions` (an own decision: it means codecs in the core's plugin). The web app gets thumbnails of
   them, and the native app starts a browser less often.

**When to look again:** when described screens get an element for images (`picture-view`), so that images are drawn in the panel for other reasons; or when
the module of texts is in the web app anyway and only the difference in size has to be paid. The place to cut is then the pure rules and the texts, not loading.
