# One logic for described screens: a proposal

2026-12-27, begun on the branch `feat/shared-screens`; see [State](#state). How described screens (ADR-0050) would follow the rule of
[ADR-0058](../adr/0058-one-logic-for-the-web-and-the-native-app.md): the logic once in Rust, a renderer for the web and one for the native app.

The native half exists: [What it costs](#what-it-costs). Whether the web moves over is the owner's decision.

Lines are without blanks, comments and tests.

## What it costs

| Part                                                                                                                    | Web today | Native | Shared today   |
| ----------------------------------------------------------------------------------------------------------------------- | --------- | ------ | -------------- |
| Logic: session, sending again and opening again, tables, arrangement (`web-core/src/screens`; the crate `screen-model`) | 3,171     | 4,872  | only the cases |
| Connection to the app, focus and keys (`features/screens`, `use-detached-screen.ts`; `app-model`)                       | 467       | 1,539  | nothing        |
| Drawing (`ui/screens`, `screen-page.tsx`; `gpui-ui/src/views/screen`)                                                   | 1,530     | 1,653  | nothing        |
| General parts it needs: the table of `ui-kit` (`record-*`); a text field, its caret, selection and undo                 | 673       | 715    | nothing        |

- **Today no line of code is shared.** The same 34 files of cases (`packages/contracts/screens` without `sessions/`) hold both sides to the same answers.
- If the web moves over, its 3,171 lines go, about 450 come for the WebAssembly boundary (judging by `text-web`, 463), and the crate is the only logic.
- The crate is half as long again as the TypeScript. Expected were 3,000 to 3,600 lines, so this proposal was wrong there. The reasons are types spelt out,
  `Option` and `match` where TypeScript has `?.` and `??`, and imports.
- The connection is larger in the native app because the browser gives the order of Tab, focus, menus and the closing of what covers something.

## Where the parts are

- **`apps/desktop-native/crates/screen-model`**: `session`, `client`, `table`, `arrange`, `described`, `typed`, and `drawn` (what a row, a button and a
  message say). No clock, no core, no renderer.
- **`app-model`**: `app/screens.rs` opens and closes, `screen_calls.rs` does what a plugin asks for, `screen_keys.rs` and `screen_tab/stops.rs` hold keys and
  the order of Tab, `screen_menus.rs` the menus, `view/screens.rs` what a drawing asks.
- **`gpui-ui/src/views/screen/`** draws. `kit/text_field` is the field, also of several lines.

What the native app has: editing, selection, ranges, paste, menus, questions, dialogs, details beside and over the list, notices, windows of rows, sorting,
folding, filters, plans and jobs. **Left out:** pictures (their text stands there), snippets, choosing files, settings, suggestions while typing, a tab in a
window of its own.

## The boundary

- **From the logic:** what to draw (elements, drafts, cursor, edited cell, notices), which row to bring into view, messages for the core.
- **From the renderer:** a key, a press, a text with the place where it was typed, the first and the last row seen.
- No heights and no scroll positions cross it.

**Two exceptions, open for the owner**, as ADR-0058 excludes "heights, rows, columns or pixels":

1. The width in rem goes into the pure functions of `arrange` (which columns stay, whether the details stand beside the list). Nothing of it is kept.
2. How many rows a page has is part of a key press, for Page Up and Page Down.

## Rules that stand in both until the web moves

| Rule                                             | Web                                                        | Native                             |
| ------------------------------------------------ | ---------------------------------------------------------- | ---------------------------------- |
| The words for a problem and for a notice         | `draft-problem.ts`, `news-text.ts` (26)                    | `drawn/words.rs` (43)              |
| What a row shows and what is wrong in it         | `table-rows.ts` (76)                                       | `drawn/row.rs`, `table.rs` (146)   |
| Buttons, their questions, the menu of a row      | `table-menu.tsx`, `screen-buttons.tsx` (126, with drawing) | `drawn/buttons.rs` (61)            |
| When a section is folded                         | in `screen-parts.tsx`                                      | `arrange::is_folded`               |
| A digit chooses a card                           | in `screen-drawing.tsx`                                    | `arrange::card_of_digit`           |
| What Enter does in a field                       | in `screen-fields.tsx`                                     | `screen_keys.rs`                   |
| What a plugin may ask for                        | `tab-screen-host.ts` (90)                                  | `screen_calls.rs` (151)            |
| How a table gives way: ticks, width, row buttons | `record-table.tsx`, `record-row.tsx`                       | `views/screen/table.rs`, `rows.rs` |

All of the first six are in the crate, so the web could take them with the session. The last two are not logic of a screen: the first talks to the app, the
second draws.

## Compromises in the native app

- The field does not say yet where a text was typed (`use-typed-at.ts` does). When a plugin changes the text while one types, the caret goes to the end.
- A toolbar wraps; rare buttons are under "More". The web takes away what has no room (`fitting`).
- A new version of a plugin closes the screen and opens it again.
- The border to the details cannot be moved. A field of several lines has one height and does not scroll with the wheel.
- A dead key does not begin the editing of a cell.

## Risks

- Until the web moves over, the session exists in both languages. That should not stay so for long.
- The web app needs the module whenever a described screen is opened. Its size is not known; that of texts has 87.8 KB with gzip.
- Places in a typed text are counted in UTF-16 units, as in the web and in the plugin's messages.

## Next

1. The owner decides: the web behind a switch, as for texts, or the crate for the native app alone, held to web-core by the cases. The first needs
   `'wasm-unsafe-eval'` in the `Content-Security-Policy` (ADR-0058).
2. With the first, the TypeScript is deleted once the switch is gone.
3. Pictures, then settings and choosing files in the native app.
