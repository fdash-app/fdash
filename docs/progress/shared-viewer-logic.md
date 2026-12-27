# One logic for the viewers: the trial with texts

The trial behind [ADR-0058](../adr/0058-one-logic-for-the-web-and-the-native-app.md), on the branch `proto/shared-viewer-logic` (from the
native prototype, not from `dev`), 2026-12-26 and 2026-12-27. It is not meant to be merged as it is.

**Result: yes, in the form "places in the file", because the native app stays** (the owner, 2026-12-27). The gain is one logic for two apps,
not fewer lines: about 5 % fewer. The alternative and its costs are compared in the ADR.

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

The trial keeps the native answers for select all and sizes, and the page's for the first read; the timeout is in its web part and the guard in the shared logic.

## The three forms

| Form                      | Who wraps                             | What crosses                                                    | Verdict                 |
| ------------------------- | ------------------------------------- | --------------------------------------------------------------- | ----------------------- |
| Rows by columns ("judge") | Rust, the browser for lines it doubts | rows, columns, the doubtful lines                               | refused by the owner    |
| Heights                   | the browser                           | eight questions the logic asks the page while it works          | works, harder to follow |
| **Places in the file**    | each renderer                         | loaded blocks, what to show, marks; bytes seen, selection, keys | proposed                |

**The boundary now.** From the logic: blocks (an id, the lines before it; its text is fetched once), what to bring into view, marks, selection,
toolbar, status, panel, bar of a large file, and what to ask of the core. From the renderer: bytes seen, bytes selected, a finger is
down, the thumb is held, a key, a button, the text of a field. The WebAssembly module imports nothing. A key that scrolls comes back as
"scroll a page", and the browser does it. Focus, copying keys and Tab are the renderer's.

**What guards it.** `packages/contracts/src/text-logic.ts` is the only source of the messages; the Rust types are generated from it.
`text-logic.process.test.ts` builds the module, drives it through the web's own `text-logic.ts` and compares every answer with the schema.
An unknown message throws. The logic says keys of texts; the words are in `apps/web/src/i18n/en.ts` and exported to the native app.

**Where a fault is looked for.** Wrong text, count, number, match, or something not loaded: `text-model`, testable without a screen. Wrong row,
jump, mark beside its word: the renderer, `text-lines.ts` and `text-drawing.ts` of `apps/web`, or `text-grid`. In the form
with heights a jump could come from either side.

**Is it worth it against two viewers?** Yes, but not by a wide margin for texts alone, which are finished on both sides. It pays with
every rule that changes later. With one or two changes a year, two viewers held by shared cases would be simpler and good enough
(ADR-0058, "The alternative, compared").

## Lines of code

Without blanks, comments and tests.

| Text           | Before                | After                                             |
| -------------- | --------------------- | ------------------------------------------------- |
| Rules, in Rust | 3,646 (with wrapping) | 3,413 `text-model`, shared                        |
| Web            | 2,928 (plugin page)   | 1,376 in the web app, 302 `text-web` (the module) |
| Contract       |                       | 176                                               |
| Native only    | 565 (drawing)         | 810 `text-grid`, 563 drawing, 110 words           |
| **Together**   | **7,139**             | **6,750**                                         |

Not in it: 626 generated lines and 115 of the build script, a part of which the plugins in Rust use too. The first form of the trial
had 6,354; the contract, the words outside the logic, the handling of a fault, the lints of the core and the corrections below are the difference.
The native side alone grew from 4,211 to 4,896.

Deleted at the end: `plugins/text-viewer/src` and `ui`. Its unit cases are in `rust/shared/text-model/tests` now (1,532 lines). They found three
faults in the Rust code: an overflow in following a file that starts anew, silence after ten failed reads while following, and "Go to
line" behind the known end of a file that had grown. The manifest stays.

**Images stay as they are.** A closer look at them (2026-12-27) found that sharing pays too little; it is decided anew once texts have shipped.
The estimate from here: 981 lines in the plugin and 1,043 in `app-model` today, 326 of native drawing. What to ask for, siblings, zoom steps,
buttons and loading would be shared, about 600 to 700 lines; drag, pinch and drawing stay with each renderer. The saving is a few hundred lines at
most.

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

Five alternating rounds of the page of today and the proposal ("places"), medians, headless Chromium, release core, Ryzen 7 9800X3D, 2026-12-27.
Little else ran at the beginning; later other agents kept the processor between 17 and 77 %, so differences of a few milliseconds mean nothing.

**Desktop**

| File                 | Form   | First opening | Later openings | Memory of the browser's page processes | Page Down to the frame | Frames while scrolling, 95 % / longest |
| -------------------- | ------ | ------------- | -------------- | -------------------------------------- | ---------------------- | -------------------------------------- |
| 1 KB                 | page   | 92 ms         | 63 ms          | 68 MB                                  |                        |                                        |
|                      | places | 58 ms         | 62 ms          | 64 MB                                  |                        |                                        |
| 1 MB                 | page   | 227 ms        | 193 ms         | 125 MB                                 | 30 ms                  | 17.6 / 19 ms                           |
|                      | places | 98 ms         | 67 ms          | 124 MB                                 | 32 ms                  | 17.6 / 19 ms                           |
| Mixed scripts, 91 KB | page   | 111 ms        | 76 ms          | 88 MB                                  | 32 ms                  | 17.6 / 18 ms                           |
|                      | places | 119 ms        | 65 ms          | 85 MB                                  | 32 ms                  | 17.6 / 19 ms                           |
| 5 GB                 | page   | 92 ms         | 67 ms          | 201 MB                                 | 32 ms                  | 17.5 / 18 ms                           |
|                      | places | 85 ms         | 69 ms          | 200 MB                                 | 32 ms                  | 17.7 / 23 ms                           |

**Phone profile, processor slowed four times**

| File                 | Page, first / later | Places, first / later | Memory: page / places | Page, 95 % of the frames | Places, 95 % of the frames |
| -------------------- | ------------------- | --------------------- | --------------------- | ------------------------ | -------------------------- |
| 1 KB                 | 486 / 277 ms        | 388 / 161 ms          | 67 / 65 MB            |                          |                            |
| 1 MB                 | 1,398 / 965 ms      | 440 / 337 ms          | 123 / 114 MB          | 18.1 ms                  | 18.2 ms                    |
| Mixed scripts, 91 KB | 864 / 534 ms        | 594 / 341 ms          | 82 / 81 MB            | 18.2 ms                  | 18.1 ms                    |
| 5 GB                 | 516 / 328 ms        | 468 / 353 ms          | 78 / 84 MB            | 18.1 ms                  | 18.1 ms                    |

- **Dragging the bar of the 5 GB file:** 95 % of the frames within 35 ms, the page 33 ms.
- **What was tuned.** In the first measurement later openings of the 5 GB file took 11 ms longer than the page and dragging 48 to 51 ms. The browser
  painted only when three blocks of up to 1,000 lines were in the document. Now each block is painted before the next is loaded, and the first text is
  there after 47 ms instead of 82 (one run). When a text opens deep in a file, only 8 KiB of its beginning are read, as the page does.
- **Memory.** The 152 MB for the 1 MB file of the first measurement were not seen again. After closing a text the browser kept about 7 MB more than after
  the page (1 to 3 runs before the tuning, not in rounds): the module and its script stay for the next text.
- **Where it is worse than the page:** on the phone profile later openings of the 5 GB file by 25 ms and its memory by 6 MB; the longest frame while
  scrolling that file on the desktop, 23 against 18 ms.
- **The other two forms**, measured the day before with the first version: later openings took 61 to 108 ms and Page Down 3 to 4 ms, as they jumped without
  the smooth scroll of the browser. Neither was a reason to choose them.

**Native app**, against its last version with a logic of its own (`690ebdf7`)

The app without its window (`text-ui`: the core as a child process, the logic, the grid of columns, 170 columns and 45 rows), release builds, each with the
core of its own commit, 7 alternating rounds, medians with the smallest and the largest. Other agents used about half of the processor.

| What                                             | Before               | Now                  |
| ------------------------------------------------ | -------------------- | -------------------- |
| Start to the first listing                       | 56 ms (51 to 210)    | 57 ms (53 to 153)    |
| Opening the 5 GB text                            | 2.1 ms (1.6 to 8.2)  | 2.4 ms (1.8 to 8.3)  |
| To its end                                       | 2.4 ms (2.2 to 4.5)  | 2.3 ms (2.1 to 4.2)  |
| 400 times Page Down, work of the app             | 17.3 ms (14.8 to 72) | 15.5 ms (15.0 to 18) |
| The longest single step or drawing of these      | 0.9 ms (0.7 to 11.2) | 0.7 ms (0.6 to 3.6)  |
| Private memory of the app without the core, 5 GB | 3.8 MB (3.4 to 4.0)  | 4.0 MB (3.6 to 4.2)  |

Nothing got slower. Not measured again: the frames and the memory of the app with its window, for which it has to be on a screen.

**Over the network**

|                              | Raw              | gzip           | brotli         |
| ---------------------------- | ---------------- | -------------- | -------------- |
| Module of the proposal       | 259.3 KB         | 111.6 KB       | 91.9 KB        |
| Module, heights / columns    | 191.6 / 212.1 KB | 90.9 / 99.9 KB | 78.6 / 85.8 KB |
| Its script in the web app    | 23.4 KB          | 9.0 KB         | 8.2 KB         |
| Plugin page: script and HTML | 169.8 KB         | 51.7 KB        |                |

The module of the proposal is built without `wasm-opt` now, so it is larger than in the first form (184.4 KB raw) and needs one tool less.
The other two forms were optimised with it. A first text costs somewhat more than twice as much over the network as today. The first load of the app does not have it: both files are fetched when a text is
opened, apart from the service worker, which fetches every build file in the background.

## What works, and what does not

The end-to-end tests of the viewers pass in both forms, through the same page objects and **under the real security header** (which allows
WebAssembly in a commit of its own on this branch): 82 with the text drawn by fdash, 82 with the plugin's page; 2 of each form are left out in the other.

- **About the frame of a page** (its background, sandbox, theme before it connects, staying loaded): these tests use the image viewer now, whose page
  keeps its frame. The assertions are the same. What the user sees of it is tested with a text too.
- **Reads held or failed:** those of the page and those of the app itself.
- **Markup:** `desktop-text-markup.spec.ts` (ADR-0058, "Consequences").
- **What the user gets another way**, with the expected values of each form side by side. The lines for the changelog belong into the step that
  switches over, as until then nobody sees it:
  - "Select all" in the text viewer takes the whole file, not only the part that is loaded.
  - More than 2 MiB cannot be copied at once from the text viewer, and it says so. Before, it copied the loaded part.
  - The text viewer writes the size of a file as the file list does (566 KiB, not 566.4 KiB).

Works beside that: files of 5 GB, search with count, go to line, follow, wrap, numbers, selecting and copying, light and dark, phone, a window of its
own, retry after a failed read, the place after a reload. The accessibility tree has the group, the status, the buttons with their state and
the text as a document. **Not tried:** a real phone, Safari and Firefox, a real screen reader, a slow network, the look of the native app (its window
cannot be photographed in this session; its tests pass).

**Needed before it can ship:** the owner's yes to `'wasm-unsafe-eval'` in the core's `script-src`. Without it the browser refuses the module (checked).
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

1. **Prepare on dev:** the header for WebAssembly, compressed static files, the build of the module in CI. The crates are in `rust/shared/`
   already. Nothing changes for the user.
2. **Finish text in the web** behind the switch: Firefox and Safari, a real phone, a real screen reader. Tests under the real header, markup, memory and
   later openings are done.
3. **Switch over:** the manifest entry instead of the page, the page's code deleted. The native app uses the same crates already.
4. **Images:** decided anew once texts have shipped.
5. **The elements for other plugins** (`text-view`, perhaps `picture-view`), with an API version, when a plugin needs them.
6. **The rest of the app** area by area. Before it `app` (3,707 lines, one state machine) has to be divided, `core_call` left behind for the desktop,
   and `view` and `dialog` taught phones and touch.

## Tools

`tooling/rust/build-text-logic.mjs` builds the module with cargo alone, as part of the web app's build. No `wasm-opt` and no `wasm-bindgen`: the
module exports `memory`, `block`, `copied`, `input`, `output_length`, `settle`, `take` and `tell`, and messages are JSON of the contract. Paths of the
machine are removed. A copy with the names of functions, for reading a fault, is `node_modules/.cache/fdash-text-logic/named.wasm`. The module
is not in the repository.

## For later

- The table of Windows-1252 is written twice in Rust: `job-runtime/src/text_scan/decoded_text.rs` and `rust/shared/text-model/src/encoding.rs`.
