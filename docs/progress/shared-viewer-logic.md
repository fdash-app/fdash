# One logic for the viewers: the trial with texts

The trial behind [ADR-0058](../adr/0058-one-logic-for-the-web-and-the-native-app.md), on the branch `proto/shared-viewer-logic` (from the
native prototype, not from `dev`), 2026-12-26 and 2026-12-27. It is not meant to be merged as it is.

**Result: yes, in the form "places in the file".** The gain is one place for each rule, not fewer lines.

## What was there twice

| Part                                            | Web page of the plugin                         | Native app                                     |
| ----------------------------------------------- | ---------------------------------------------- | ---------------------------------------------- |
| Reading in pieces, encodings                    | the same rules                                 | the same rules, held by vectors                |
| Search, count, next and previous                | the same                                       | the same                                       |
| Line numbers, "Go to line"                      | the same                                       | the same                                       |
| Following a growing file                        | the same                                       | the same                                       |
| Place kept with the tab, options, keys          | the same                                       | the same                                       |
| First read                                      | 8 KiB for the encoding, then the place         | 256 KiB                                        |
| Select all                                      | the loaded part, with a note                   | the whole file, copied up to 2 MiB             |
| Sizes                                           | 566.4 KiB                                      | 566 KiB                                        |
| Timeout of a read, guard while a finger scrolls | yes                                            | no                                             |
| Scrolling while selecting past an edge          | the browser                                    | its own                                        |
| Wrapping                                        | the browser, with the widths of the real fonts | columns of one fixed font, widths from Unicode |
| Screen reader                                   | the text                                       | header and status only                         |

The trial keeps the native answers for the first read, select all and sizes; the timeout is in its web part and the guard in the shared logic.

## The three forms

| Form                      | Who wraps                             | What crosses                                                    | Verdict                 |
| ------------------------- | ------------------------------------- | --------------------------------------------------------------- | ----------------------- |
| Rows by columns ("judge") | Rust, the browser for lines it doubts | rows, columns, the doubtful lines                               | refused by the owner    |
| Heights                   | the browser                           | eight questions the logic asks the page while it works          | works, harder to follow |
| **Places in the file**    | each renderer                         | loaded blocks, what to show, marks; bytes seen, selection, keys | proposed                |

**The boundary now.** From the logic: blocks (an id, the lines before it; its text is fetched once), what to bring into view, marks, selection,
toolbar, status, panel, bar of a large file, and what to ask of the core. From the renderer: bytes seen, bytes selected, a finger is
down, the thumb is held, a key, a button, the text of a field. The WebAssembly module imports nothing. A key that scrolls comes back as
"scroll a page", and the browser does it.

**Where a fault is looked for.** Wrong text, count, number, match, or something not loaded: `text-model`, testable without a screen. Wrong row,
jump, mark beside its word: the renderer, `text-lines.ts` and `text-drawing.ts` of `apps/web`, or `text-grid`. In the form
with heights a jump could come from either side.

**Is it worth it against two viewers?** Yes, but not by a wide margin for texts alone, which are finished on both sides. It pays with
every rule that changes later, and because images, screens and the rest of the app would follow the same way. If the native app
were given up, there would be no reason for it.

## Lines of code

Without blanks, comments and tests.

| Text           | Before                | After                                             |
| -------------- | --------------------- | ------------------------------------------------- |
| Rules, in Rust | 3,646 (with wrapping) | 3,184 `text-model`, shared                        |
| Web            | 2,928 (plugin page)   | 1,356 in the web app, 463 `text-web` (the module) |
| Native only    | 565 (drawing)         | 786 `text-grid`, 565 drawing                      |
| **Together**   | **7,139**             | **6,354**                                         |

Deleted at the end: `plugins/text-viewer/src` and `ui` with 1,210 lines of tests, whose cases move to `text-model`. The manifest stays.

**Images (estimate, not built):** 981 lines in the plugin and 1,043 in `app-model` today, 326 of native drawing. What to ask for, siblings, zoom steps,
buttons and loading would be shared, about 600 to 700 lines; drag, pinch and drawing stay with each renderer. The saving is a few hundred lines at
most, so images come second and only if the text side proves itself.

## Wrapping, fonts and scripts

A browser takes a glyph from another font when the first has none, and that glyph has its own width: East Asian characters are not always two
columns, emoji are wider than two on some systems, and a phone has other fonts than a desktop. Counting columns is therefore right only for
characters of the fixed font. With the browser as the only judge none of it matters, and that was checked:

- Row starts equal to the plugin page in Czech prose, code with tabs and long words, Chinese, Japanese, Korean, emoji with joiners and flags,
  combining marks, Arabic, Hebrew, Hindi and Thai, on desktop, phone and at 150 % zoom (12 comparisons). 1,002 random and mixed lines: all equal.
- With 19 px letters 3 lines differ. The page there gives itself more space at the sides, as its root font grows too; most likely the reason, not proven.
- Marks and selections were on the right characters, and a copy of all was equal to the file.
- The native app counts columns still. For texts in fallback fonts its rows may be too long or short, as before this trial.

## Measured

@@MEASURED@@

## What works, and what does not

Existing end-to-end tests of the text viewer, run against the trial through the same page objects: @@E2E@@

- **About the frame of the plugin page** (its element, loading, mark, address): the tests would be rewritten or go.
- **Differences to decide:** select all takes the whole file (2 tests), sizes have three digits, the first read is 256 KiB.
- **Missing:** with one panel, Tab does not go back from the text to the header; a finger that moves sideways over the text goes to
  the next tab, because the text is not in a frame any more.

Works beside that: files of 5 GB, search with count, go to line, follow, wrap, numbers, selecting and copying, light and dark, phone, a window of its
own, retry after a failed read, the place after a reload. The accessibility tree has the group, the status, the buttons with their state and
the text as a document. **Not tried:** a real phone, Safari and Firefox, a real screen reader, a slow network, the look of the native app (its window
cannot be photographed in this session; its tests pass).

**Needed before it can ship:** `'wasm-unsafe-eval'` in the core's `script-src`. Without it the browser refuses the module (checked).
The core sends static files uncompressed and the service worker keeps every build file, so the module costs its raw size there.

## How a plugin describes it

A proposal in the language of ADR-0050, to be frozen by nobody yet. The existing element `image` is a small picture beside words, so the
names are others.

| Element        | Properties                                                                                                                                       | Messages                                                                                            | A plugin may add                                                                          |
| -------------- | ------------------------------------------------------------------------------------------------------------------------------------------------ | --------------------------------------------------------------------------------------------------- | ----------------------------------------------------------------------------------------- |
| `text-view`    | `label`; `source`: `{ from: "file", file }` or `{ from: "plugin", length }`; `wrap`, `numbers`, `follow` as beginning values; `marks`, `buttons` | `text { from, to }` (only for a text of the plugin), `press`, `place { byte }` once it stands still | up to 8 buttons; up to 1,000 marks as byte ranges with a tone; text for logs and previews |
| `picture-view` | `label`; `file`; `siblings`: the images of the folder or a list; `zoom`: fitted or a number; `buttons`                                           | `press`, `shown { file }`, `place { zoom }`                                                         | up to 8 buttons; its own order of siblings                                                |

- fdash keeps for itself what every text has: Find, Go to line, Numbers, Wrap, Follow, their keys and texts. A plugin cannot rename them.
- A text of the plugin comes in pieces of at most 256 KiB, as rows of tables do. Search in it covers what is loaded at first; the core's scan
  reads files only.
- **Viewers without code:** a manifest entry `{ "viewer": "text-view" }` is enough for the built-in text viewer. No plugin process is started for it.
- **Kept options** stay the settings of the plugin (ADR-0052, ADR-0053). **Open with** and **windows of their own** work on the tab kind
  "viewer" and do not change; the trial uses both.
- **The page API** stays for PDF and for plugins of others. `text.url` and `page.text()` lose their only built-in user and stay while the API version
  that has them is supported.

## Size when the rest of the app follows

All of `app-model` as WebAssembly, optimised for size: 2,687 KB raw, 999 KB gzip, 709 KB brotli. The comparison of names (ICU data) alone is 1,198 / 453 / 318 KB,
and a browser has that built in (`Intl.Collator`); without it about 390 KB brotli are left (by subtraction, not built). The web app's main scripts are about
1,330 KB raw today and would lose what moves. So the first load grows by a few hundred KB compressed, and the core should compress static files before that.

## Steps

Each leaves `dev` releasable.

1. **Prepare on dev:** the header for WebAssembly, compressed static files, the build of the module in CI with its pinned tools. The crates
   `text-model` and `text-web` go to a place both apps may depend on. Nothing changes for the user.
2. **Finish text in the web** behind the switch: Tab and the sideways finger, the decisions above, the plugin's unit cases moved to Rust, all end-to-end
   tests in both forms, Firefox and Safari, a real phone.
3. **Switch over:** the manifest entry instead of the page, the page's code deleted. The native app uses the same crates already.
4. **Images** the same way, after a look at whether step 2 was as simple as the trial says.
5. **The elements for other plugins** (`text-view`, then `picture-view`), with an API version, when a plugin needs them.
6. **The rest of the app** area by area. Before it `app` (3,707 lines, one state machine) has to be divided, `core_call` left behind for the desktop,
   and `view` and `dialog` taught phones and touch.

## Tools

`apps/desktop-native/tools/web-module.mjs` builds the module with cargo and `wasm-opt` of binaryen `version_134.a`, pinned by its checksum and kept in
`node_modules/.cache`. No `wasm-bindgen`: the interface is written by hand (463 lines). The built module is in the repository on this
branch only, so that the web app builds without Rust; step 1 decides whether it stays so.
