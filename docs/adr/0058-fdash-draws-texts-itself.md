# ADR-0058: fdash draws texts itself, with one logic in Rust

- **Status:** Accepted (owner, 2026-12-27: the text of a file in the app's own page, and `'wasm-unsafe-eval'` in its policy)
- **Date:** 2026-12-27

## Context

The built-in text viewer was a page of a plugin in a sandboxed frame. Its rules (reading in pieces, encodings, search, line numbers, following,
selecting) were TypeScript in that page, so no other client of the core could use them, and a client without a browser would have to write and
correct each of them again. The owner wants viewers to be components of fdash with one logic and a thin renderer for each platform (2026-12-26), and set
the limits: nothing may be wrapped once by the browser and once by Rust, and a few lines less are not worth code that is harder to maintain.

## Decision

1. **The logic is in Rust** (`rust/shared/text-model`): reading in pieces, encodings, search and matches, line numbers and "Go to line", the place in the
   file, following a file that grows, the buttons, options and keys, selecting and copying as ranges of bytes.
2. **The renderer** wraps, draws, scrolls, and turns a point into a character and back. In the web app that is the browser with the document's own text, so it
   selects and reads it to a screen reader as any text.
3. **The boundary** has no heights, rows, columns or pixels and asks no question. The logic says which blocks are loaded, what to bring into view, what is
   marked and selected, and what the toolbar says. The renderer says which bytes are seen, what was selected, and which key or button was pressed.
   - `packages/contracts/src/text-logic.ts` is the only source of the messages: the Rust types are generated from it, and a test drives the real module
     and checks every answer against it. A message that one side does not know is an error, never silence.
   - The logic says the key of a text and its values. The words are in the app's dictionary (`textViewer`).
   - A fault in the module is final for its instance: the view shows it with Retry, which starts a new one at the kept place.
4. **In the web app** the logic runs as WebAssembly (`rust/shared/text-web`), loaded when the first text is opened. It is drawn in the panel and not in a frame.
5. `rust/shared/` is no part of the core: no crate of the core depends on it, and its crates name no third-party crate of their own. Those of `fdash-contracts` (`regress`, `url` and what they need) come with it.
6. **The plugin `text-viewer` stays** as the declaration: which files it opens, its settings, the switch that turns it off. The manifest of API 0.6 asks for a
   page, so it has one of a few lines, which only the app of an older version, still open after an update, loads. No API changes. How a plugin of others could name such
   a view is open; `page.text` and `text.url` stay for them.
   (Replaced by [ADR-0060](0060-viewers-are-plugins-composed-of-elements.md): the plugin is written in Rust and composes the viewer from elements, any plugin can do the same, and the page
   and the settings are gone.)
7. PDF, images and the pages of other plugins stay in their frames.
8. Described screens (ADR-0050) in the web app move to the shared logic later, after the text viewer has shipped and proved itself (owner, 2026-12-27).

## Alternatives considered

- **Rust counts columns and wraps, the browser judges the lines it doubts.** Two judges of one wrap, chosen by the content. Built, refused by the owner.
- **The logic scrolls and asks the page how high a block became.** Built. Eight questions that are valid only at the right moment, and a fault in scrolling
  can be on either side.
- **Rust draws pixels on a canvas.** No selection, no search of the browser and no screen reader without a second, hidden document. Not built.
- **A viewer for each client, held together by shared cases.** No WebAssembly, no change of the policy, the content stays in the sandbox, and a rule of the web app
  can be corrected without Rust. Cases hold pure rules well, but loading, search and following badly: these are conversations over time, and there the
  faults were. It would have been right if the owner had refused the policy or the text outside the frame.
- **The shared logic, with the text still in a frame.** Three variants. None was built or measured, so what they cost in code and speed is not known. All
  keep the frame's opaque origin, and only the policy of plugin pages would need `'wasm-unsafe-eval'`, not the app's.
  - (a) The logic runs in the plugin's frame, which has a toolbar of its own.
  - (b) The same, but the frame bundles `ui-kit` and React for the toolbar.
  - (c) fdash draws the toolbar, only the text is in the frame, and messages link the two.

  Refused by the owner on 2026-12-27 for the simplest form, whose speed is measured. If stronger protection is wanted later, (c) is the one to take: only the
  web part changes then, not the logic.

## Consequences

- One place for each rule. The cases that moved from the plugin to Rust found three faults, each corrected once.
- **More code here, not less:** 2,978 lines of the page became 1,393 in the web app, 302 of the module, 176 of the contract and 3,413 of the logic (without blanks,
  comments and tests). It pays only with a second client that uses the logic.
- `pnpm build` needs cargo with the target `wasm32-unknown-unknown` for the web app too, as for the plugins in Rust. The module is not in the repository;
  `FDASH_BUILT=1` takes one that is there.
- **The content of a file leaves the sandbox.** Lost: a frame of an opaque origin with a policy of its own, where markup that slipped through could reach
  neither the core nor the app. In the app's own document it could do all that the user may. What holds instead:
  1. **Only text nodes.** The lines of a file reach the document at one place (`text-lines.ts`, `element.append(text)`), never as HTML, an attribute, an address or a
     title. Control characters, NUL among them, are shown as pictures of themselves.
  2. **A test** (`desktop-text-markup.spec.ts`) opens, copies and searches a file with scripts, event attributes, `javascript:` addresses, elements that close
     the page's own, bidirectional controls and NUL. It watches every function and property that reads markup, all attributes and titles, requests,
     dialogs and violations of the policy, and fails when that one line uses `innerHTML` (tried). The name of the file has markup too, and the text is looked at in a
     window of its own as well.
  3. **The app's policy** as a second line: no inline script, no event attribute, nothing from elsewhere.

  Bidirectional controls are kept as characters, as before: they may turn the order in their own line, not in the next.
- **`script-src` of the app has `'wasm-unsafe-eval'`.** It allows to compile WebAssembly, not `eval` or `new Function`. Tests of the core and of the browser hold the
  exact list; the pages of plugins and the content of files do not get it.
- **What the user gets another way:** "Select all" takes the whole file, more than 2 MiB cannot be copied at once and that is said, and sizes are written as in the list.
- **Size:** a first text costs 111.6 KB for the module and 8.2 KB for its script with gzip, against 51.7 KB for the page. The core sends the
  module compressed, as all files of the app (it has 259 KB unpacked). The app's own first load does not have them; the service worker fetches them in the background.

## Measured

Medians in milliseconds, page before / now, headless Chromium, release core, Ryzen 7 9800X3D, 2026-12-27. The phone is a profile with the processor slowed 4 times.

A text of 1 MB, the form before against this one in ten alternating rounds, until the text is painted. Chromium runs the sandboxed frame in a process of its own; its headless
shell does not, which flatters the page. A counting loop in both documents showed that the slowdown reached the frame each time.

| 1 MB                                     | First opening | Later openings |
| ---------------------------------------- | ------------- | -------------- |
| Desktop, frame in a process of its own   | 231 / 99      | 184 / 86       |
| Phone, frame in a process of its own     | 1,441 / 677   | 1,212 / 453    |
| Desktop, frame in the process of the app | 178 / 90      | 155 / 64       |
| Phone, frame in the process of the app   | 1,128 / 526   | 854 / 330      |

A text of 5 GB and the memory, on the branch it was tried on, five rounds, frame in the process of the app, not measured again. Other work used 17 to 77 % of the processor
at times, so a few milliseconds mean nothing.

| File          | First opening | Later openings | Memory in MB |
| ------------- | ------------- | -------------- | ------------ |
| 1 MB, desktop |               |                | 125 / 124    |
| 1 MB, phone   |               |                | 123 / 114    |
| 5 GB, desktop | 92 / 85       | 67 / 69        | 201 / 200    |
| 5 GB, phone   | 516 / 468     | 328 / 353      | 78 / 84      |

Scrolling and dragging the bar are as smooth as before (95 % of the frames within 18 and 35 ms); the longest frame while scrolling the 5 GB file was 23 instead of
18 ms. After a text is closed about 7 MB more stay in use (1 to 3 runs).

Rows began at the same characters as in the page in Czech, Chinese, Japanese, Korean, Arabic, Hebrew, Hindi, Thai and emoji, on desktop, phone and at 150 % zoom.
Not tried: Firefox, Safari, a real phone, a real screen reader, a slow network.
