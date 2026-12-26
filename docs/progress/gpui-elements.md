# Elements of a plugin screen in GPUI

What GPUI can draw of a described plugin screen, and what a description has to contain so that it can. Written for the
notation of described screens; the prototype of the native desktop app is a separate document.

**Sources.** The published source of `gpui` 0.3.0 (2026-12-09), `gpui-component` 1.1.0 (2026-12-21) and `gpui-base`
1.1.0, all Apache-2.0, read on 2026-12-26. `gpui-component` depends on the official `gpui` at exactly `=0.3.0` (its
feature is called `gpui-pre`, and only its macros come from a crate of that name), so the three fit together.
`gpui-base` holds behaviour without a look, as Radix does for our ui-kit; `gpui-component` is the styled layer on it.

**What this is not.** Everything below was read in the source, its examples and its tests. None of the components were
compiled or run for this document. `gpui` states that it is before 1.0 and breaks its API between versions.

In the tables: **there** names the type that exists; **moderate** is work of ours on existing parts; **hard** says why.

## Elements

### Table

| Need                               | State                   | With what, and what to know                                                                                                                                                                                                                                    |
| ---------------------------------- | ----------------------- | -------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| Long virtual table                 | there                   | `table::DataTable` with `TableState<D: TableDelegate>`, on `uniform_list`: only visible rows are drawn. **All rows have one height**; it is a size of the table, not of a row.                                                                                 |
| Rows loaded in parts               | there                   | `has_more`, `load_more`, `load_more_threshold`. `rows_count` is asked first, so a count, or at least "there is more", must be known.                                                                                                                           |
| Sorting                            | there                   | `Column::sort`, `perform_sort`, and `perform_multi_sort` with column keys in order of priority. The delegate sorts; the table only reports.                                                                                                                    |
| Column widths                      | there                   | `Column::width`, `min_width`, `max_width`, `resizable`, `TableEvent::ColumnWidthsChanged`. Widths are **pixels**. A width by share of the table ("the rest") is moderate: we compute pixels from the width we get.                                             |
| Selection of rows, a cell          | there                   | `row_selectable`, `multiple`, `cell_selectable`. The selection follows rows through sorting only when `row_key` names them; the source asks for `u64` keys that are not built from the position, for every row or for none.                                    |
| Row menu                           | there                   | `TableDelegate::context_menu` with `PopupMenu`; `RightClickedRow`.                                                                                                                                                                                             |
| Editable cells                     | moderate                | No editing mode in the table. `render_td` may return any element and `DoubleClickedCell` says where. One input for the cell being edited is a good fit; an input in every cell means one entity with state per visible cell, made and dropped while scrolling. |
| Rows of different heights, wrapped | moderate, less complete | `gpui::list` (heights measured as they are drawn) or `virtual_list` of `gpui-component` (heights given). Neither has columns, sorting or selection.                                                                                                            |

### Inputs and forms

| Need                    | State    | With what, and what to know                                                                                                                                                                                        |
| ----------------------- | -------- | ------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------ |
| Text, multi-line text   | there    | `Input` with `InputState`, `Textarea` with `TextareaState`: selection, undo, IME, clipboard. `gpui` alone has no input element, only the interface to the system's text input (`EntityInputHandler`) and examples. |
| Number                  | there    | `NumberInput` with `step`, `min`, `max`; the value is clamped when the input loses the focus. The value is text, so "not a number yet" is a state to expect.                                                       |
| Password                | there    | `InputState::masked`, `Input::mask_toggle`.                                                                                                                                                                        |
| Select, several values  | there    | `Select`, `Combobox` (`multiple`, `searchable`). Options are a list with a value each.                                                                                                                             |
| Checkbox, switch, radio | there    | `Checkbox` (also undecided), `Switch`, `Radio`. They keep no state: the owner passes `checked` at every drawing.                                                                                                   |
| Date, date with time    | there    | `DatePicker` with `DatePickerState`, ranges and presets. The value is a calendar date without a zone (`jiff::civil`).                                                                                              |
| Validation              | moderate | `pattern` and `validate` answer only yes or no. A message is `Field::error`, whose text is ours. We run the rules and show the message; when (typing, leaving the field, sending) is our decision too.             |
| Form layout             | there    | `Form` and `Field`: `label`, `description`, `error`, `required`, `visible`, columns with `col_span`.                                                                                                               |
| Label read with a field | moderate | The source of `Field` sets no accessibility attribute, so the label has to be given to each control again (`aria_label`, `accessibility_label`). The renderer does this from one description of the field.         |

### The rest of a screen

| Need                                   | State            | With what, and what to know                                                                                                                                                                                                                  |
| -------------------------------------- | ---------------- | -------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| Buttons, groups, a button with a menu  | there            | `Button`, `ButtonGroup`, `DropdownButton`. Kinds by role (primary, danger, ghost), not by colour.                                                                                                                                            |
| Progress                               | there            | `Progress` from 0 to 100, `loading` while the total is unknown, `Spinner`.                                                                                                                                                                   |
| Tabs                                   | there            | `TabBar` with `Tab`. The owner holds the selected one.                                                                                                                                                                                       |
| Steps                                  | there            | `Stepper` draws the steps; which step comes next and whether it may is ours.                                                                                                                                                                 |
| Dialogs                                | there            | `open_dialog`, `open_alert_dialog`, `open_sheet`. The content is a function that **may run again while the dialog is open**; state made inside it is lost.                                                                                   |
| Notifications                          | there            | `Notification` with a type, a title, an action and an id that replaces an older one; system notifications as an option.                                                                                                                      |
| Images from bytes                      | there            | `img` with `gpui::Image` (bytes and a format): PNG, JPEG, WebP, GIF, SVG, BMP, TIFF, ICO, PNM. No AVIF in the list. `with_loading` and `with_fallback` draw the states.                                                                      |
| Images from a URL                      | not as it is     | `img` fetches a URL by itself, but only when the app sets an HTTP client (the default one is empty), and it follows every redirect. A plugin's network permission would not be asked. Bytes must come through the core.                      |
| Links                                  | there            | `Link` with `href` or a handler. Which addresses may open is our check.                                                                                                                                                                      |
| Rich text                              | there, by format | `TextView` draws Markdown and simple HTML. Highlighted code needs an optional feature that adds megabytes. HTML with CSS or scripts of a plugin is **hard**: there is no browser.                                                            |
| Empty, loading, failed                 | mostly there     | `Empty`, `Skeleton`, `Spinner`; the table has `render_empty` and `loading`. A failed state with "Try again" is moderate: `Alert` or `Empty` with a button.                                                                                   |
| Focus order                            | there            | Tab stops with `tab_index` and groups, otherwise in the order of drawing; focus stays inside a dialog. Keys are bound to actions in a key context, so an element with focus wins over the screen.                                            |
| Accessibility                          | there, with care | AccessKit on Windows, macOS and Linux. An element is reported only with **an id and a role**, plain text in a cell only through `cell_label`, a changed status only through `LiveRegion`. Not tested with a screen reader for this document. |
| Narrow widths                          | moderate         | `container_query` gives the width an element got, and its content may differ by it. That content cannot influence the size of the element. No component turns a table into cards by itself; the renderer has to.                             |
| Free drawing, own CSS, a web component | hard             | Painting exists (`canvas`), but it is Rust code of the app. A plugin's own CSS has nothing to apply to.                                                                                                                                      |

## State and events

- **The whole tree is built again for a drawing.** Elements are values that are dropped after each frame. Only two things
  live on: an `Entity` that somebody holds, and state kept under the id of an element that was drawn in the frame before.
  A description that is a full tree of data for the current state fits this; a list of changes to a tree would first have
  to be applied to a tree of ours.
- **Identity is an id, unique below the nearest ancestor with an id.** `gpui` finds hover, scroll position, keyed state and
  the accessibility node by it. With an id from the position, an inserted row moves the state of all rows below it, and a
  screen reader sees other elements.
- **The text of an input belongs to the input.** `InputState` holds the text, cursor, selection, undo history and the
  unfinished text of an IME. `set_value` replaces the text, **clears the undo history, moves the cursor to the end** and
  emits no change. So a screen may not send the text back at each key press. The description gives a first value; after
  that the input reports changes, and a new value is set only when the plugin really wants another one.
- **Small controls are the opposite.** A checkbox, tabs or the steps are given their value at every drawing and report a
  wish to change it.
- **Select, date and table hold state in an entity too**: what is open, the marked option, scrolling, widths. The renderer
  keeps a map from the element's id to its entity, makes it when an id appears and drops it when the id is gone.
- **Drawing is on the main thread and cannot wait.** Work runs in a task (`cx.spawn`, `cx.background_spawn`) and ends with
  a change of state and `cx.notify()`. A task that nobody holds is cancelled. For a screen this means that every answer of
  a plugin is a new state, that "loading" and "failed" are parts of the state, and that nothing in the description is a
  function to be called while drawing.
- **An answer may be late.** Between an event and the plugin's answer the user can type on or leave the screen. Events and
  answers need a number or a revision, so that an old answer does not overwrite a newer state.

## What a description must contain, and what it must avoid

1. **It must contain a stable id for every element that has state or can be used, and a key for every table row** that
   comes from the data (a path, a record's id), never from the position. Selection, focus, scrolling, half-written text and
   screen readers all depend on it.
2. **It must avoid owning the text of an input while it is edited.** It gives the first value and rules as data (required,
   smallest and largest, pattern, message), and it gets changes, at the latest when the form is sent. Setting a value later
   is an explicit act, not a side effect of every redraw. The same holds for the open menu, the cursor and scrolling.
3. **It must avoid anything only a browser can draw or run, and anything that is called during drawing**: CSS, pixels and
   colours, HTML, a URL of an image to be fetched by the UI, a callback per cell. In their place: roles (primary, danger,
   muted), a column's kind and share of the width, one height for all rows of a long table, texts with a format (date,
   size, number), images as bytes from the core, and loading, empty and failed as states that are data.

Two smaller ones follow from the tables: every control has a text label, also when it shows only an icon, and an editable
table names the kind of input per column, so that one input at a time can be opened in the cell being edited.

## Not verified

- How the components look and behave when run, their speed with large tables, and how much they add to the size of the app.
- Screen readers and IME on Windows and on Linux.
- Whether the components keep compiling with later versions of `gpui`; 1.1.0 is bound to exactly 0.3.0.
