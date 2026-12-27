# One logic for described screens: a proposal

2026-12-27, begun on the branch `feat/shared-screens`; see [State](#state). How described screens (ADR-0050) would follow the rule of
[ADR-0058](../adr/0058-one-logic-for-the-web-and-the-native-app.md): the logic once in Rust, a renderer for the web and one for the native app.

**Recommendation: yes, after texts are finished in the web.** Unlike images ([shared-images.md](shared-images.md)), most of a screen is logic without a
counterpart in the browser, and the native app has almost none of it yet: it draws a screen in an example program, without a session and without editing. If it is
not shared, about 3,000 lines have to be written a second time.

Lines are without blanks, comments and tests. "Today" is counted, the rest is an estimate.

## Shared: a crate `screen-model`

| Part                                                                                                                                                                                                                                   | Lines in web-core today |
| -------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- | ----------------------- |
| Session: updates and versions, the queue of messages, opening again, handing over to another window, typed texts until they are answered, drafts and refusals, texts typed ahead of the next record, dialogs, notices, windows of rows | 2,200                   |
| Tables: cursor, selection, ranges, editing of a cell, keys, paste                                                                                                                                                                      | 557                     |
| How bars and grids are arranged (137), shortcuts (37), what has room (90), places of edits in a text (48)                                                                                                                              | 312                     |
| **Together**                                                                                                                                                                                                                           | **3,069**               |

The native `app-model` has 553 lines that read and update a screen; they would go into this crate. 3,000 to 3,600 lines of Rust are expected.

## Separate: each renderer

|                                                   | Web                                                                | Native                                                |
| ------------------------------------------------- | ------------------------------------------------------------------ | ----------------------------------------------------- |
| Drawing                                           | 1,373 (`ui/screens`), 157 (its page), general parts of ui-kit      | 577 today; more for cells, dialogs, details and menus |
| Connection to the app                             | 408 (`features/screens`), part of which goes away                  | new, in `app-model`                                   |
| Text field: caret, selection, undo, input methods | the browser; 67 (`use-typed-at`, counted above), 30 (`came-along`) | 565, exists                                           |
| Names of blocks for React                         | 24                                                                 | none                                                  |
| WebAssembly boundary                              | about 450, judging by `text-web` (463)                             | none                                                  |

## The boundary

- **From the logic:** what to draw (elements, drafts, cursor, edited cell, notices), which row to bring into view, messages for the core.
- **From the renderer:** a key, a press, a text with the place where it was typed, the first and the last row seen.
- No heights and no scroll positions cross it.

**Open, one exception.** Which columns go away in a narrow table depends on its width (`table-room.ts`, `room.ts`). Two ways:

1. The renderer passes one number, the width in rem, to a pure shared function and gets the columns that stay. It is asked only when the width changes, and
   nothing comes back into the logic. **Recommended.**
2. The 90 lines are written twice and held by vectors.

The first is a width at the boundary, which ADR-0058 excludes ("no heights, rows, columns or pixels"), so the owner has to agree to it.

## State

The crate `apps/desktop-native/crates/screen-model` has the session, tables, arrangement, shortcuts and places of edits. It passes the shared cases of
`packages/contracts/screens` (`user-interface` and `decisions`), the same files that web-core's tests read. Nothing uses it yet.

It has **4,069 lines, more than the 3,000 to 3,600 expected for the whole**, and the client is still missing: sending messages again, opening again, handing over
to another window and calls of the plugin. Work stopped there for a decision. The width of the screen stands only in the pure functions of `arrange`; whether
it may is still open (above).

## Risks

- Places in a typed text are counted in UTF-16 units in the web and in the plugin's messages. The crate has to count so too, whatever GPUI counts.
- The number of lines hardly falls. The gain is that the session, the hardest part, is not written a second time.
- Until the web moves over, the session exists in both languages. That should not stay so for long.
- The web app needs the module whenever a described screen is opened. Its size is not known; that of texts has 87.8 KB with gzip.

## Order

1. The crate, with the cases of web-core's tests for screens (932 lines) moved to it.
2. The native renderer against a public sample plugin, with editing.
3. The web behind a switch, as for texts. It needs `'wasm-unsafe-eval'` in the `Content-Security-Policy` (ADR-0058), the owner's decision.
4. The TypeScript is deleted.

Steps 1 and 2 are of use without step 3, but then the rules exist twice. If the owner decides against WebAssembly in the web app, the crate should be written
for the native app alone and held to web-core by vectors.
