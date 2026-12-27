# ADR-0058: One logic for the web and the native app, and a renderer of its own for each

- **Status:** Proposed. A trial with the text viewer exists on the branch `proto/shared-viewer-logic`, behind a switch
  ([shared-viewer-logic.md](../progress/shared-viewer-logic.md) has the numbers). Nothing of it is on `dev`.
- **Date:** 2026-12-27

## Context

The text and the image viewer exist twice: as pages of plugins in TypeScript (web, Electron) and in Rust in the native
app (ADR-0054). Every rule of searching, numbering, following and loading is written and corrected twice. The owner wants
them to become components of fdash that a plugin only describes, with one logic and a thin renderer for each platform
(2026-12-26), and set the limits of it on the same day: nothing may be wrapped once by the browser and once by Rust, and
a few lines less are not worth code that is harder to maintain.

Three divisions were built and measured:

1. **Rows by columns.** Rust counts columns and wraps; the browser is asked only about lines it could lay out in another way.
2. **Heights.** The browser wraps every line. The logic scrolls, and asks the drawing how high a block became and what is where.
3. **Places in the file.** The drawing wraps, scrolls and decides which character is where. Only data and byte places cross.

## Decision

1. The third division. **Shared, in Rust:** reading in pieces, encodings, search and matches, line numbers and "Go to line",
   the place in the file, following a file that grows, the buttons, options and keys, selecting and copying as ranges of
   bytes. **Of each renderer:** wrapping, drawing, scrolling, and turning a point into a character and back.
2. The boundary has no heights, rows, columns or pixels and asks no question. The logic says which blocks are loaded, what to
   bring into view, what is marked and selected, and what the toolbar says. The renderer says which bytes are seen, what was
   selected, and which key or button was pressed. It speaks once for each event, never for each character.
3. In the web the logic runs as WebAssembly, loaded when the first text is opened, in the panel and not in a frame. The text
   stays text of the document: the browser wraps, scrolls, selects and reads it to a screen reader.
4. The native app keeps its grid of columns as a renderer (`text-grid`) beside the logic (`text-model`).
5. A plugin names the viewer and what it adds, in the language of the described screens (ADR-0050). The proposal for the
   elements is in the progress document. No API is frozen by this ADR.
6. PDF stays a page of a plugin, and the API for pages stays.
7. Images follow after text is finished on both sides, with the same rule: what to ask for, siblings, steps of zoom and
   buttons are shared; drag, pinch and drawing are of each renderer.

## Alternatives considered

- **Rows by columns.** Fast, but two judges of one wrap, chosen by the content. Refused by the owner.
- **Heights.** It works and wraps as the page does. The logic calls into the page while it works, eight questions that are valid
  only at the right moment, and a fault in scrolling can be on either side. More is shared, and more has to be known to read it.
- **Logic in TypeScript for both.** The native app would need a JavaScript engine. QuickJS was about three times slower than V8
  and has no `Intl` (ADR-0054); V8 costs size and memory the native app was made to save (not measured here).
- **Rust draws pixels in the web too.** One renderer, but text on a canvas has no browser selection, no search of the browser and no
  screen reader without a second, hidden document. Against the goal that the web stays a classic page. Not built.
- **Two viewers with shared vectors (today).** The cheapest now, and no WebAssembly. Each rule is still written twice, and vectors
  exist only for encodings, places on the bar and typed lines, not for loading, search and follow.

## Consequences

- One place for each rule. In the trial a fault in following a file that grew by thousands of lines was corrected once.
- The number of lines falls little: 7,139 to 6,354 for the text viewer. The gain is that no rule is written twice.
- The web app gets a second language in its build: the module is built from Rust with pinned tools. A contributor to the web
  drawing needs no Rust as long as the built module is there.
- The core's `Content-Security-Policy` has to allow `'wasm-unsafe-eval'` in `script-src`. This allows WebAssembly, not `eval`.
  It is a change of a security header and the owner's decision.
- Wrapping may differ between the web and the native app, as it does today.
- When more of the app's logic follows, the web app has to load it at the start; the sizes are in the progress document.
