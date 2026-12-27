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

**Ground of the decision: the native app stays.** The owner said so (2026-12-27). Without it there would be one viewer, in TypeScript, and
nothing to share.

Three divisions were built and measured:

1. **Rows by columns.** Rust counts columns and wraps; the browser is asked only about lines it could lay out in another way.
2. **Heights.** The browser wraps every line. The logic scrolls, and asks the drawing how high a block became and what is where.
3. **Places in the file.** The drawing wraps, scrolls and decides which character is where. Only data and byte places cross.

## Decision

The reason is **one logic for two apps, not saved lines**: 7,139 lines become 6,750, about 5 %.

1. The third division. **Shared, in Rust:** reading in pieces, encodings, search and matches, line numbers and "Go to line",
   the place in the file, following a file that grows, the buttons, options and keys, selecting and copying as ranges of
   bytes. **Of each renderer:** wrapping, drawing, scrolling, and turning a point into a character and back.
2. The boundary has no heights, rows, columns or pixels and asks no question. The logic says which blocks are loaded, what to
   bring into view, what is marked and selected, and what the toolbar says. The renderer says which bytes are seen, what was
   selected, and which key or button was pressed. It speaks once for each event, never for each character. Focus, the clipboard
   and the Tab key belong to the renderer.
   - **One contract:** `packages/contracts/src/text-logic.ts` is the only source. The Rust types are generated from it, the
     TypeScript types inferred, and a test drives the real module and checks every answer against it. A message that the logic
     does not know is an error on both sides, never silence.
   - **Words stay in the apps.** The logic says the key of a text and its values. The words are in the dictionary of the web app,
     exported to the native app; numbers and sizes are written by each app's own formatter (`sizeFormat`).
   - **A fault in the module is final for its instance.** The view shows it with Retry, which starts a new instance at the kept place.
3. In the web the logic runs as WebAssembly, loaded when the first text is opened, in the panel and not in a frame. The text
   stays text of the document: the browser wraps, scrolls, selects and reads it to a screen reader.
4. The native app keeps its grid of columns as a renderer (`text-grid`). The logic (`text-model`) and its WebAssembly module (`text-web`) are
   in `rust/shared/`, a place of neither app: no crate of the core depends on them, and they have no third-party crates.
5. A plugin names the viewer and what it adds, in the language of the described screens (ADR-0050). The proposal for the
   elements is in the progress document. No API is frozen by this ADR.
6. PDF stays a page of a plugin, and the API for pages stays.
7. Images stay as they are, a viewer for each app: a look at them found that sharing pays too little there. That is decided anew once
   texts have shipped.

## Alternatives considered

- **Rows by columns.** Fast, but two judges of one wrap, chosen by the content. Refused by the owner.
- **Heights.** It works and wraps as the page does. The logic calls into the page while it works, eight questions that are valid
  only at the right moment, and a fault in scrolling can be on either side. More is shared, and more has to be known to read it.
- **Logic in TypeScript for both.** The native app would need a JavaScript engine. QuickJS was about three times slower than V8
  and has no `Intl` (ADR-0054); V8 costs size and memory the native app was made to save (not measured here).
- **Rust draws pixels in the web too.** One renderer, but text on a canvas has no browser selection, no search of the browser and no
  screen reader without a second, hidden document. Against the goal that the web stays a classic page. Not built.
- **Two viewers held by shared cases.** The web keeps its viewer in TypeScript, the native app its own in Rust, and both run the same cases.
  This is the real alternative; the next section compares it.

## The alternative, compared

A second reader of the branch judged it (2026-12-27); there is no number for a year, as the viewer has a history of four commits in one week.

| Change                                       | Shared logic                                                                            | Two viewers held by shared cases        |
| -------------------------------------------- | --------------------------------------------------------------------------------------- | --------------------------------------- |
| A rule (search, follow, loading, numbers)    | once, in Rust, with one test                                                            | twice, in two languages, plus a case    |
| A new button or message                      | contract, Rust, words, sometimes both renderers                                         | both viewers, words                     |
| Look, touch, wrapping                        | each renderer                                                                           | each viewer: the same                   |
| A fix for the web by somebody without Rust   | not possible in a rule                                                                  | possible                                |
| Fixed upkeep                                 | contract, 302 lines of the module, 115 of its build script, a step in CI, the header    | the format of the cases and two runners |

- **For the alternative.** The best finds came from shared cases, not from shared code: three faults in the Rust code, and a
  drift of 10 % against 1 %. No WebAssembly, the header stays, and the content of a file stays in the sandbox. A text costs 51.7 KB (gzip) over the network
  instead of 120.6 KB (111.6 KB module, 9.0 KB script). It has 389 lines more (468 when it was judged).
- **For the shared logic.** Cases hold pure rules well (encodings, lines, binary files, places), but loading, search and follow badly: those are
  conversations over time, and there the faults were. The web side shrinks from 2,928 lines to 1,376 (1,332 when it was judged, 1,337 by the second reader's count). Cargo and the
  WebAssembly target are needed for the plugins in Rust anyway.
- **Which one.** With rules that change regularly in both apps the shared logic wins; with one or two changes a year the alternative is simpler and good
  enough. **The alternative is right if the owner refuses the header or the text outside the frame.** Nothing is lost then: `text-model`, its tests
  and the native renderer stay, only `text-web` and the web's part go.

## Consequences

- One place for each rule. The unit cases that moved from the plugin to Rust found three faults in the Rust code, in following and
  in "Go to line"; each was corrected once.
- The native side alone grew from 4,211 lines to 4,896, because the logic is a part of its own there now.
- The web app gets a second language in its build: `pnpm build` needs cargo and the target `wasm32-unknown-unknown`, as the
  plugins in Rust do. The built module is not in the repository. `FDASH_BUILT=1` takes one that is there.
- **The content of a file leaves the sandbox.** What is lost: the plugin's page shows it in a frame of an opaque origin with a policy of its own.
  Markup that slipped through there could reach neither the core nor the app. In the app's own document it could do all that the user may.
  What holds instead:
  1. **Only text nodes.** The lines of a file reach the document at one place (`text-lines.ts`, `element.append(text)`), never as HTML, an attribute, an
     address or a title. Control characters, NUL among them, are shown as pictures of themselves.
  2. **A test** (`desktop-text-markup.spec.ts`) opens, copies and searches a file with scripts, event attributes, `javascript:` addresses, elements that close
     the page's own, bidirectional controls and NUL. It watches every function and property that reads markup, all attributes and titles, requests, dialogs
     and violations of the policy, and fails when that one line uses `innerHTML` (tried).
  3. **The app's policy**, as a second line: no inline script, no event attribute, nothing from elsewhere.

  Bidirectional controls are kept as characters, as in the page of today: they may turn the order in their own line, not in the next.
- The core's `Content-Security-Policy` has to allow `'wasm-unsafe-eval'` in `script-src`. This allows WebAssembly, not `eval`.
  It is a change of a security header and the owner's decision.
- Wrapping may differ between the web and the native app, as it does today.
- When more of the app's logic follows, the web app has to load it at the start; the sizes are in the progress document.
