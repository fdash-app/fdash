# What plugins may not do, and semantic types

Analysis of 2026-12-28 at `1669c96d8` (0.14.0, plugin API 0.7.0) for [later.md](later.md) "First after the release". Approved by the owner on 2026-12-29 with the answers in section 4. Section 5 says what is built and where it differs.

The rule: components make the recommended look the easy way and restrict only with a reason. A plugin says what something means, never a concrete size, colour or style.

**In short**

- Most refusals have a reason and stay. Thirteen rows of the tables below go or get looser; the largest are what may stand in a row, a line and a bar, and lists that end at 7, 12 or 24.
- Three words for everything that is read: `tone`, `strong`, `announce`. Today one field, `style`, mixes the three.
- All of it is an addition: plugin API **0.7.1**. No plugin has to change or be built again.

## 1. What is refused today

Reasons: **S** security or a broken plugin, **R** readability or accessibility, **D** cannot be drawn, **M** protects from a mistake, **none**.

### What may stand where

| Refusal                                                                               | Where                                                   | Reason                                                                                            | Proposal                                                                                                                        |
| ------------------------------------------------------------------------------------- | ------------------------------------------------------- | ------------------------------------------------------------------------------------------------- | ------------------------------------------------------------------------------------------------------------------------------- |
| A row takes no text, button, field, bar or menu; they need a column around them       | types of both SDKs (`RowPart`, `holds!(Row: ...)`)      | none: the contract takes any part, and `ScreenRow` draws a part without a column as one inside it | **Drop.** A row takes whatever a column takes, each with a share of the width; a bar stays the way to put controls side by side |
| A row takes a text view in Rust, but not in TypeScript                                | `RowPart`                                               | none, the two differ                                                                              | **Drop**, with the row above                                                                                                    |
| A line takes no menu                                                                  | types, `ScreenLine`                                     | none: not built                                                                                   | **Loosen:** a menu, and an image of the size `line`                                                                             |
| A line takes no field, select, check box or filter                                    | the same                                                | D: a line is one unit high, a field with its frame needs a bar                                    | Keep, say why                                                                                                                   |
| A bar takes no progress and no image                                                  | types, `BarPart`                                        | none: not built                                                                                   | **Loosen:** both, the image in the size `line`                                                                                  |
| Buttons only as `actions` of a banner, a section, details, and in the menu of a table | types                                                   | none, but nobody missed it                                                                        | Keep for now; when somebody needs more, they take what a menu takes                                                             |
| A second header, or a header inside another part                                      | both SDKs                                               | D: the strip of the tab is there once                                                             | Keep, say why                                                                                                                   |
| A splitter moves only between rows, columns, tables and text views                    | web-core `arrangement.ts`                               | D: the others have no height of their own to share                                                | Keep, say why                                                                                                                   |
| One text view in two places                                                           | both SDKs, `structure.ts`                               | M: it has one place in the text and one selection                                                 | Keep; the message already names the way out                                                                                     |
| The same part in both arrangements of `byRoom`, but not alike                         | both SDKs                                               | M: what the user typed would belong to two different parts                                        | Keep                                                                                                                            |
| Two parts, rows, columns or groups with the same key                                  | both SDKs                                               | M: a press or a text could reach the wrong one                                                    | Keep                                                                                                                            |
| Only one button marked as the main one is drawn as such                               | web-core, [plugins.md](../plugins.md) "One main button" | R                                                                                                 | Keep (question 3)                                                                                                               |

### What an element may say

| Refusal                                                                    | Where                       | Reason                                                                   | Proposal                                                                                                                |
| -------------------------------------------------------------------------- | --------------------------- | ------------------------------------------------------------------------ | ----------------------------------------------------------------------------------------------------------------------- |
| `strong`, `quiet` and `status` of a text exclude each other                | contract `text.style`, SDKs | none                                                                     | **Drop** (section 2)                                                                                                    |
| No tone for a title, a bar, a line, a fact, the badge of a card, a section | contract, SDKs              | none                                                                     | **Drop** (section 2)                                                                                                    |
| A filter without choices fails the drawing                                 | both SDKs, contract `min 1` | M, but the list is often made from data and empty at first               | **Loosen:** the SDK leaves such a filter out                                                                            |
| `units` and `atLeast` other than whole and half numbers fail the drawing   | both SDKs                   | D: half a unit is whole pixels                                           | **Loosen:** the SDK rounds to the nearest half and says so in the log. Below 1, above 200 or not a number stays refused |
| `shares` from 0.01 to 1,000, a splitter from 1 to 99 percent               | contract, SDKs              | M: a part of no size cannot be found again                               | Keep                                                                                                                    |
| No `shortcut` for a select, a filter or a link                             | contract, types             | none: not built                                                          | **Loosen:** it moves the focus to the first two and opens a link                                                        |
| The `icon` of a button in a row of a table has no effect                   | web app                     | none: not built                                                          | Keep for now, say so in the guide                                                                                       |
| `repeats` (a held key) with `confirm` or `danger`                          | types, both SDKs            | M: a held key would delete many things                                   | Keep, the guide says why                                                                                                |
| `repeats` of a field without `onSubmit`; a field without `bind` or `value` | types, both SDKs            | M: there is nothing to run or to show                                    | Keep                                                                                                                    |
| Links other than `https://`                                                | contract                    | S: no `javascript:`, no `file:`                                          | Keep, say why                                                                                                           |
| A picture from anywhere but the plugin's files or its store; a stored SVG  | contract, web app           | S: no request to a foreign address, no code in a picture                 | Keep, say why                                                                                                           |
| No colour, size in pixels, font or CSS                                     | contract                    | R: themes, contrast, finger and mouse, and a renderer that is no browser | Keep, say why. A plugin that needs its own look has a page                                                              |
| Icons only by one of 15 words                                              | contract                    | R: the same action has the same sign everywhere                          | Keep; a missing word is an addition                                                                                     |

### Keys, calls and files

| Refusal                                                                                  | Where                    | Reason                                             | Proposal                 |
| ---------------------------------------------------------------------------------------- | ------------------------ | -------------------------------------------------- | ------------------------ |
| Escape, Tab, Enter, Space and the keys of the context menu as shortcuts                  | contract `KEPT_CHORDS`   | R: without them nobody at a keyboard gets out      | Keep, the guide says why |
| The names `undo`, `redo`, `done`; two shortcuts of a screen that begin with the same key | contract, manifest check | M                                                  | Keep                     |
| `chooseFiles`, `showFile`, `openSettings` while the user is elsewhere                    | web app                  | S: a plugin must not take the screen from the user | Keep, say why            |
| A viewer reads files only of the folder that was opened                                  | both SDKs, core          | S                                                  | Keep                     |
| Sets, maps and dates in a kept state; a second `savedState` or `remembered`              | both SDKs                | M: JSON would lose them                            | Keep                     |

### Limits that are numbers

They stand in `SCREEN_LIMITS` (`screen-limits.ts`) or beside the element. The code gives the general reason "a description comes from plugin code, which may be broken or hostile". Only where the column "From" says more did I find a reason for the number itself.

| Limit                                            | Number                   | From                                                     | Proposal                                                                                               |
| ------------------------------------------------ | ------------------------ | -------------------------------------------------------- | ------------------------------------------------------------------------------------------------------ |
| One update                                       | 512 KiB                  | S                                                        | Keep. This is the limit that really protects, so the lists below need no small ones of their own       |
| Elements, depth, entries of a list, rows at once | 2,000 / 12 / 1,000 / 400 | S                                                        | Keep; the message for elements already says "in a table"                                               |
| Choices of a filter                              | 7                        | "which all show"; but `FilterBar` scrolls sideways       | **Loosen** to 1,000 as every list. The guide and the log advise a `select` above 7                     |
| Facts of a card, buttons of a row                | 12 / 12                  | none found                                               | **Loosen** to 1,000 as every list                                                                      |
| Columns of a table                               | 24                       | none found                                               | **Loosen**, for example for a table read from a file. Proposed 100; first measure how 100 columns draw |
| Level of a row in a tree                         | 0 to 8                   | none found; the indent takes the width                   | **Loosen:** any level is taken, the indent stops at 8                                                  |
| Label, key, text                                 | 1,000 / 8,000 / 20,000   | S; a key may be a path                                   | Keep                                                                                                   |
| Text of the plugin's own in a text view          | 256 KiB                  | half of an update                                        | Keep; a longer one is a file                                                                           |
| Kept state, remembered values, a stored picture  | 16 KiB / 16 KiB / 64 KiB | S                                                        | Keep                                                                                                   |
| Files watched, neighbours, shortcuts of a screen | 32 / 50 / 100            | neighbours: more than anybody presses while a file opens | Keep                                                                                                   |

These answers follow one rule worth writing into [plugins.md](../plugins.md): **what is only unwise is advised in the log, what is unsafe or cannot be drawn is refused.** `AuthorAdvice` in both SDKs already does the first.

## 2. Semantic types

### Today

| Meaning                  | Words                                            | Which elements                            |
| ------------------------ | ------------------------------------------------ | ----------------------------------------- |
| `tone`                   | info, success, warning, error, quiet             | text, banner, cell, choice of a filter    |
| `style` of a text        | quiet, strong, status, title                     | text (`title` is what `ui.title` writes)  |
| `style` of a button      | primary, danger                                  | button, also in rows                      |
| Icon                     | 15 words                                         | button                                    |
| Size, shape of a picture | line, small, large / portrait, square, landscape | image; the shape also in tables and cards |
| Width of a column        | fit, wide; with little room below or hide        | table                                     |
| `show`                   | always, never                                    | parts of a menu                           |
| `collapsed`              | yes, no, auto                                    | section                                   |
| Kind                     | code, number, search / number, path              | field / column                            |
| Room                     | `units`, `atLeast` in lines of text, `shares`    | row, column, details                      |

Both SDKs have the same words. In TypeScript they are options (`{ tone: "warning" }`), in Rust methods (`.tone(Tone::Warning)`). A `quiet` text looks the same by its style and by its tone (`text-muted-fg`).

### Proposal: three words for all that is read

| Word       | Says                                    | On                                                                                            |
| ---------- | --------------------------------------- | --------------------------------------------------------------------------------------------- |
| `tone`     | info, success, warning, error, quiet    | text, banner, cell, choice of a filter; new: title, bar, line, fact, badge of a card, section |
| `strong`   | this counts more than what is around it | text, cell                                                                                    |
| `announce` | a screen reader says it when it changes | text                                                                                          |

They go together freely. Controls take no tone: a button says what it does (`primary`, `danger`), a field what is wrong with it (`error`). `quiet` stays a tone, as "it needs nobody" is the other end of "it needs you"; a text cannot be quiet and an error at once, which is right.

```ts
ui.text("Saved", { tone: "success", strong: true, announce: true });
ui.title("3 files are missing", { tone: "warning" });
ui.bar([ui.text("Read only"), ui.spacer(), ui.button("Unlock", unlock)], { tone: "warning" });
ui.facts([{ name: "Checksum", value: "differs", tone: "error" }]);
```

```rust
ui.text("Saved").tone(Tone::Success).strong().announce();
ui.title("3 files are missing").tone(Tone::Warning);
ui.bar(|ui| {
    ui.text("Read only");
    ui.spacer();
    ui.button("Unlock").on_press(unlock);
})
.tone(Tone::Warning);
ui.facts([Fact::new("Checksum", "differs").tone(Tone::Error)]);
```

| Proposal                                | With the present tokens                                                                                                 | A native renderer                                                         |
| --------------------------------------- | ----------------------------------------------------------------------------------------------------------------------- | ------------------------------------------------------------------------- |
| `tone` of a title, fact, badge, section | The colour `--fd-tone-*` and its sign (`ToneIcon`); `quiet` is `--fd-muted-fg` without a sign                           | One table from the five words to a colour and a sign                      |
| `tone` of a bar or a line               | The sign at its beginning, and its texts without a tone of their own take the colour. The background stays (question 2) | The same                                                                  |
| `strong`                                | `font-semibold`, as today                                                                                               | The heavier weight of its font                                            |
| `announce`                              | Nothing to see; `role="status"`, as today                                                                               | The announcement of the platform, or nothing, without a change in plugins |

**Old words.** `style: "quiet"`, `"strong"` and `"status"` mean `tone: "quiet"`, `strong` and `announce` from then on. fdash reads them as long as it reads 0.7; both SDKs mark them as deprecated. They go with the next version that breaks something for another reason. `ui.title` and `style` of a button stay.

**`units`.** Recommended: keep. A unit is a line of text with its room, 22 px with a mouse and 30 px with a finger, so it follows the input and the density and is no concrete size. Words such as "narrow" and "wide" would each need a number that fits every plugin, and `atLeast` would need words too. The guide should lead to `shares` and name `units` for a part whose content has a known width (question 1).

## 3. What it costs

- **An addition, plugin API 0.7.1.** New optional fields, and wider limits on what only plugins send (ADR-0048 decision 3, [plugins.md](../plugins.md) "When the version of the API rises"). The fingerprint of 0.7.0 stays as it is, 0.7.1 gets its own. `pnpm api:update` has the last word on this; it was not run, as there is no code.
- **Versions:** both SDKs 0.7.1, fdash the next minor, as for every feature.
- **A plugin that uses the new words** says `^0.7.1`. An older fdash refuses it at install instead of drawing it without them.
- **Built-in plugins:** only the text viewer uses an old word, in three places of `plugins/text-viewer/src/viewer.rs` (`.quiet()` once, `.status()` twice). It then needs `^0.7.1`. The others need nothing.
- **In the repository:** the sample screens (`tooling/sample-screens`), the samples of both SDKs, the guide, a behaviour case for each new field.
- **The plugin outside this repository:** runs on without a change or a build. Which old words it uses was not looked at.
- Were the old words dropped at once, it would be 0.8: every plugin refused until it is built again, for no gain to the user.

**Steps,** each merged alone:

1. `tone`, `strong`, `announce` in the contract, both SDKs and the web app; the text viewer and the samples use them.
2. Refusals: row, line, bar; the filter without choices; rounding of `units`; the limits. The columns only after a measurement.
3. `shortcut` for select, filter and link.
4. The guide: the reasons marked "say why" above, and the rule of advice and refusal. Each step writes its own part.

## 4. Questions for the owner, answered on 2026-12-29

All three as recommended: numbers stay, a bar with a warning gets the sign and coloured text, one main button is highlighted.

1. **Do widths stay numbers?** A plugin says "the list of shelves is 10 lines of text wide", and it is wider on a phone, where text has more room. The other way is words: "narrow", "middle", "wide".
   **Recommended: numbers stay.** They already follow the size of the text. Three words would soon be too few, and somebody would ask for a fourth.
2. **How much colour does a bar with a warning get?** Example: a bar "Read only". Either a small warning sign and the text in the colour of a warning, or the whole strip coloured.
   **Recommended: the sign and the text.** It is calm and needs no new colours. The whole strip needs four new backgrounds in both themes, and can come later without a change in plugins.
3. **May a screen show two main buttons?** Example: "Save" and "Save and close" both marked as the main one. Today fdash highlights only one of them.
   **Recommended: leave it so.** Two highlighted buttons tell the user nothing. It refuses nothing either: both are there and work.

## 5. As built

| Step                                            | State     |
| ----------------------------------------------- | --------- |
| 1. `tone`, `strong`, `announce`                 | Built     |
| 2. The refusals that are dropped or loosened    | Built     |
| 3. `shortcut` for a select, a filter and a link | Built     |
| 4. The guide with the reasons of what stays     | Not begun |

Where it differs from the plan above:

- **A table keeps 24 columns.** Measured with 5,000 rows in headless Chromium, development build: a window of 1,280 px has room for 17 columns. With 100 the other 83 are single letters on the second line, and a page of scrolling takes 0.6 to 0.75 s instead of 0.1 s (24 columns). More columns help only in a table that scrolls sideways, which is in [later.md](later.md).
- **Every built-in plugin says `^0.7.1`,** not only the text viewer: a test holds them all to the version of the SDK they are built with.
- **The badge of a card has `badgeTone`** beside it, as `badge` is a text alone and stays one.
- **The sign of a tone is read out everywhere** in a described screen. Until now only the sign at what is wrong in a cell was.
- **The old words end in the SDKs.** `style: "quiet"` and `.quiet()` send `tone` now; the field `style` comes only from plugins built with SDK 0.7.0.
- **A closure with parts in Rust may end with a finished part,** because `title` and `line` answer a value that takes the tone. A function without a result that ends with one needs a `;`.
- **The shortcut of a select or a filter behind the dots of a menu** puts the focus on the dots, and `focus(key)` finds a filter as it does a select.
