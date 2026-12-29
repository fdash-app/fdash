# The text viewer

fdash draws texts itself, without a frame ([ADR-0058](../adr/0058-fdash-draws-texts-itself.md)). It shows a text file of any size with little memory. The first
design and what was measured for it: [plan](../progress/large-text-viewer-plan.md).

| Part                                      | What it does                                                                                              |
| ----------------------------------------- | --------------------------------------------------------------------------------------------------------- |
| `plugins/text-viewer`                     | The viewer: a described screen in Rust around one text element. It has the header, the rows and the words |
| `rust/shared/text-model`                  | The logic. No I/O, no drawing: it says what to ask, and the answers come back to it                       |
| `rust/shared/text-web`                    | The logic as a WebAssembly module, one instance for each open text                                        |
| `packages/contracts/src/text-logic.ts`    | The messages between the module and the web app                                                           |
| `apps/web/src/infrastructure/text-logic/` | The module (`text-logic.ts`), what it asks of the core (`text-source.ts`), the lines in the document      |
| `apps/web/src/features/text-viewer/`      | An open text (`text-session.ts`, `open-texts.ts`), its drawing (`text-drawing.ts`)                        |
| `apps/web/src/features/screens/`          | The text element: opening it (`open-screen-text.ts`), ahead of the plugin too (`use-text-ahead.ts`)       |
| `apps/web/src/ui/text-viewer/`            | The scrolled text and its bars, loaded with the first text                                                |

**The viewer is a plugin as any other** ([how it was moved](../progress/text-viewer-plugin.md)): fdash has only the text element, and no source of it names the viewer.

**The boundary.** The logic says which blocks are loaded, what to bring into view, what is marked and selected, what is said of it and what to ask of the core. The web app
says which bytes are seen, what was selected, which key was pressed and what the plugin wants. Everything is counted in bytes of the file. So a wrong text, count, match or something not
loaded is a fault of `text-model`, testable without a page; a wrong row, a jump or a mark beside its word is one of `text-lines.ts` or `text-drawing.ts`.

**The content is only characters.** `text-lines.ts` puts the lines into the document as text nodes, the one place that does. Never give the content of a file to anything that
reads markup, an attribute, an address or a title: it is in the app's own document. `desktop-text-markup.spec.ts` guards it.

The logic (`rust/shared/text-model/src/`) has four layers. A layer uses only those before it, and says what is so; words come from the last one alone:

| Folder    | What it holds                                                                                                                  |
| --------- | ------------------------------------------------------------------------------------------------------------------------------ |
| `reader/` | `TextReader`: the bytes, the encoding, blocks and lines, and the questions to the core. It does not know who looks at the text |
| `view/`   | `TextView`: one look at a text. What is loaded and seen, places, line numbers, search, matches and selection                   |
| `text.rs` | `Text`: one text, its reader and all its views. The one way from outside to a reader or a view                                 |
| `viewer/` | `TextViewer`: a `Text` with one view, as the element draws it. What a plugin asks and is told, keys, following a file, notes   |

- **Several views of one text** (`text.rs`): `Text::open` answers the key of a new view; `view` reads it and `at` acts on it. `Text` hands each answer of the core to every view itself.
  `close` takes the key and cancels what that view asked. `end` takes the text and says which scans the core has to end: the model does no I/O, so whoever carries its questions ends them. The rule for every holder: the source of a text
  aborts all its own requests when the text ends (`end()` of the web app's `TextSource`).
- **A text in memory** (`own-text-source.ts` of the web app): the reader asks the same questions as for a file, and the app answers them from the text, without the core. Case is ignored by the browser's regular
  expressions (`iu`), which fold every letter as the core does; `rust/vectors/text-search.json` has the cases of both. It has at most 256 KiB, is never taken for binary, and `set` says that it is another
  text now (`Text::replace`), as neither size nor time would tell. The text element of plugins shows it ([described-screens.md](described-screens.md#texts)).
- **Two ways, one code.** A file of at most 2 MiB and 20,000 lines is loaded whole and the browser scrolls it with its own bar. Of a larger one only the text around what is
  seen is loaded (`view/loader.rs`).
- **Reading** (`reader/bytes.rs`, `parts.rs`): parts of 256 KiB, at most 4 MiB kept, and those beyond it that a view still waits for. Each answer has the size and the time of the file (`Content-Range`, `Last-Modified`), those of the file that was opened for it.
  An answer that goes to the end the file had before it was opened tells that end as the size, as it may have grown since: what is told always fits the bytes.
- **Encoding** (`reader/charset.rs`, `letters.rs`): the one that was chosen, else a mark (UTF-8, UTF-16), else all of a small file (2 MiB) decides, else the first part of a large one with bytes over 127. The module knows only UTF-8 and UTF-16. For a file that is
  neither it asks the core once (`GET /fs/encoding`, [text-scans.md](text-scans.md)), which answers the encoding and its 128 letters from 0x80 on; UTF-8 costs no question more. Of a file opened deep only the first 8 KiB
  are read for it. A file is binary by the core's text test; a test compares both. The reader finds it out once: a view that opens later takes what is known, until it is another file.
- **The choice of the encoding** (`Text::read_as`, `TextEncodingViewDto`): it belongs to the screen that gives `encoding` to the element, as the text viewer does in its menu, and says itself when the encoding is a guess (`hasGuessedEncoding`). For a screen that
  does not, the frame offers it where there is a doubt (guessed, broken bytes, binary) or a choice was made, and the text element draws it above the text. The note about broken or binary bytes is fdash's in both cases. The choice
  is kept with the tab beside the place (`TextPlace.encoding`; `null`: the user chose that the bytes tell it), also that of a screen (`keepChosen`), so a reload reads the text right at once. Another encoding opens every view of the text anew where it stands, as another file does.
- **A small file is shown before all of it is here** when its first 256 KiB are ASCII only, which reads the same in every encoding without a mark (`Decoding::Begun`). Nothing behind them is
  read as text before all of it is here, so the text never changes under the reader. Whether it has too many lines to be loaded whole goes by its first part until then. A file with other
  letters in its first part waits for all of it.
- **Blocks** (`reader/file.rs`, `lines.rs`): at most 64 KiB and 1,000 lines, the first one 150 lines (`FIRST_LINES`), as laying lines out is what takes longest on a phone. What a higher window lacks comes
  with the next block, right after the first paint. They are cut from any byte on, forwards or backwards. A line over 2 KiB is shown in pieces, a break that is not in the file.
- **The length of a piece** (`reader/piece_length.rs`) is `breakLinesAfter` of the text element, 1 to 16 KiB. A block holds whole pieces only, so four of the longest fit into one, and what is read ahead need not grow. A row is laid out and
  painted whole, however little of it is seen. So without word wrap a file that is one long line of Japanese is what costs most: on a phone profile a frame took up to 0.3 s with 16 KiB, 1 s with 32 and 2 s with 64. ASCII costs far less.
  A change breaks the loaded text anew from the bytes that are kept, at the same place (`OpenView::load_again`). A text that is opened ahead of its plugin begins with 2 KiB and
  gets the length with the first answer. The viewer offers it as its setting "Break lines longer than".
- **Which file an answer belongs to** (`reader/bytes.rs`). One with the size and the time that are known is of the file that is known. Any other waits for a look: the last KiB of the last part that is kept is read again, asked for
  after the answer came. When it is the same, the file was the same one all the time in between: the answers that waited are taken, or asked for again when only the time changed; then no part is kept, and what was compared stays for the next look. After three times in vain it is a failure. Else it is another file. A question asked
  before the bytes that are kept were there is outside that time, so its answer is asked for again. An answer that has these bytes itself and is of a larger file, as those of Follow, needs no look. How large the file is goes by the
  answers that are taken, not by the look, which may see more already: else a file that is written all the time would be asked for without a pause.
- **A file that changes.** One that grew goes on. Of another one all that is known is dropped: "The file has changed." with Retry, which reads the same place.
- **Follow** (`viewer/follow.rs`): while the end is in view it asks for more a second after each answer (`REST_MS`; how long the answer took says nothing of the disk, as it came over a line), and stays at the end. Scrolled up, or in a window nobody sees, it asks nothing; seen again, at once. A new file under the old name is shown from its end;
  one that is missing is asked for ten times a second apart and then every ten seconds, for as long as it is followed; from then on the reason is said, with Retry.
- **Line numbers** (`view/numbers.rs`): counted on from a block whose first line is known, else the core is asked ([text-scans.md](text-scans.md)) when the reader stays at a place for 150 ms.
- **Go to line** (`view/line_search.rs`) and **Find** (`view/search/`, `view/marks.rs`, `viewer/find_bar.rs`): the core searches, for small files too. A small file is searched 200 ms after the last letter, a large one when a match is asked for. Matches are
  asked for a few views around what is seen. A search waits for the rest of a small file whose first part is shown already, as that may tell another encoding.
- **Selection** (`view/selection.rs`): a range of bytes, so "Select all" is the whole file, whatever is loaded. Up to 2 MiB can be copied at once; for more a note says so.
  "Select all" of the browser (the menu of a phone) is the same: it begins with `selectstart` at the page, and what it selected in the document stays, as a phone takes its handles and its menu
  away from a selection that is set anew (`TextSelected.keep`). It ends with the text, and a handle dragged beyond the edge scrolls line by line, as the text is a selection region ([styling.md](styling.md)).
  The logic is told what the user selected before it is told or does anything else (`TextSession.resume`): the browser says that later, and a block that came in between would put the former selection back
  and let go of the line with the new end. A selection that is set anew because its lines are others is set in the direction the user made it (`selectBetween`), or a drag that goes on would lose the other end.
  The browser forgets the selection of a text behind another tab; it is set again when the text is shown, and ends if the user writes or selected something elsewhere then.
- **The match with a number** (`view/search/counts.rs`): the core counts the matches of each part of the file, so only those of one part are asked for. No row of the viewer offers it yet.

The web app:

- **What a text waits for** is one answer of the core, however it is opened: its first bytes. All else runs beside that or was loaded before. `tests/opening.rs` counts the round trips of the logic,
  `*-open-by-name.spec.ts` those of the app; a change that adds one fails there.
  - The tab opens by the name of the file, and the text is read, while the core is asked what the content is ([plugin-pages.md](plugin-pages.md), `OpenedByName`).
  - The code is loaded ahead once the app has nothing to do (`use-viewers-ahead.ts`), not on a device that asks to save data nor on a slow connection.
  - A viewer of a plugin holds this too when its manifest says `"reads": "text"`: fdash opens the file at the tap (`use-text-ahead.ts`), and the first text element of the screen for that file takes the open text up.
    What the plugin sends comes beside that, never before it.
- **Opening** (`ui/screens/screen-text-view.tsx`): the element is there at once and can have the focus; the code that draws a text comes with the first one (`ui/text-viewer/text-part.ts`).
  When it cannot be loaded, the element says so with Retry.
- **Painting** (`text-session.ts`): each piece of work is painted before the next one is loaded (`after-paint.ts`).
- **Rows** (`text-lines.ts`): one element for each line; blocks out of view are not laid out (`content-visibility`). Line numbers are CSS counters, so they are in no selection and no copy, and a screen
  reader does not read them; the header says the number of the line at the top.
- **The place** (`text-anchor.ts`): when blocks come or go above, or the width changes, the row at the top stays. It is saved as a byte with the tab (`text-places.ts` of web-core), and the first paint after a reload is there.
- **Matches** (`text-marks.ts`) are CSS custom highlights, so the text itself is not touched.
- **The bar** (`text-bar.tsx`) of a large file is a `role="scrollbar"` for all of it; without word wrap a second one stands for the width of what is loaded.
- **Options**: word wrap and line numbers are what the plugin says of its text; the plugin keeps them for the user.
- **Other tabs** (`open-texts.ts`): four texts at most keep their place, search and selection; for one more the oldest that no panel shows ends. A closed tab ends its text, also one
  that is still on its way.
- **Keys**: the text takes its own keys before the app does. They are matched as every shortcut (`chordCode`), with Cmd of a Mac as Ctrl (`text-chord.ts`).
  When the control with the focus vanishes (Retry, Stop, a row that closes), the open row or the text takes the focus. Escape and Tab in the rows "Find" and "Go to line" stay there; Tab in the text switches panels.

Known limits:

- When something is put into a file that also grows, while several parts are on their way, an old part can stay beside new ones until the file changes again: the look is at a part that is kept, not at the answers that wait.
- When only the time of a file changed, the blocks a view has loaded stay as they were, and nothing says so.
- A file replaced by one of the same size within the same second is not noticed: the core tells the time in whole seconds.
