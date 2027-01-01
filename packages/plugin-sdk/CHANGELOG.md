# Changelog of @fdash-app/plugin-sdk

What changes for people who write plugins of fdash in TypeScript: the SDK, and what fdash does with a plugin. The changes of
`@fdash-app/contracts`, which is published with the SDK at the same version, stand here too. The SDK in Rust has
[its own changelog](https://github.com/fdash-app/fdash/blob/main/packages/fdash-plugin-sdk/CHANGELOG.md), and what users
notice is in [the changelog of fdash](https://github.com/fdash-app/fdash/blob/main/CHANGELOG.md), also what came for plugin
authors up to fdash 0.13.0. The style is that of [Keep a Changelog](https://keepachangelog.com/en/1.1.0/).

The version of the SDK counts its own changes. Each section names the version of the plugin API it is made for, where the
`api` range of your manifest starts. Until 1.0 a breaking change raises the middle number (0.7.0) and all else the last (0.6.4).

## Unreleased

Made for plugin API 0.7.2.

A plugin built with an earlier SDK 0.7 runs on without a change. With this one set `api` in the manifest to `^0.7.2`; an older fdash refuses the plugin then.

### Added

- **A field for the name of a new entry** in the form of a command: a text field with `"format": "entryName"`. fdash checks the name in the command's folder as New folder does, says at once when it is taken and does not send such a form.
- **`shows` at a plan**: an optional path. When the job of the plan is done, the cursor of the panel that asked goes to that entry, also when the step was skipped because the entry was there.
- **Changes without the preview**, when the owner allows it: `"permissions": { "changes": "direct" }` in the manifest and `actions.submitPlan(plan).directly()` for each plan, from commands, tasks and screens. A plan that deletes files or replaces them unasked is always previewed. See "Changes without the preview" in the [guide](https://github.com/fdash-app/fdash/blob/main/docs/plugins.md).
- A task may answer `actions.submitPlan(plan)`, as a command does. `{ plan }` stays.
- A command of your manifest can have a `shortTitle`, shown inside the submenu of its category ("New" and then "Text file"); everywhere else the whole `title` shows.
- The category `new` is one of fdash's own, for commands that make something new. "New folder" is in it.
- **Editors:** a manifest can name `contributes.editors`, each with a `screen`, found and chosen as viewers are. The user opens one with "Edit" (F4) or "Open with"; it takes a viewer's place in the same tab, at the same place in a text.
- **`ui.textEdit`, a text to edit:** `const edit = textEdit(openText(file))` and `ui.textEdit(edit, { label })`. fdash keeps what is typed over a crash and a restart, undoes it, saves the file, marks the tab, asks before it closes and never writes over somebody else's change. The plugin gives `edit.save`, `edit.undo` and the like to its buttons and hears facts such as `edit.isChanged`, never the text. With `search.replacement`, `edit.replace` and `edit.replaceAll` replace what is searched, and `edit.replaced` says how many. In a test: `seeEdit`. See "Texts to edit" in the [guide](https://github.com/fdash-app/fdash/blob/main/docs/plugins.md).

### Changed

- The stylesheet of pages (`page/fdash-page.css`) marks a focused button with a 1 px outline instead of 2 px, as fdash does now.

## 0.7.1 - 2026-12-29

Made for plugin API 0.7.1.

A plugin built with SDK 0.7.0 runs on without a change. With this one set `api` in the manifest to `^0.7.1`; an older fdash refuses the plugin then.

### Added

- **What things mean is said with three words that go together:** `ui.text("Saved", { tone: "success", strong: true, announce: true })`. `strong` counts more than what is around it, and `announce` is read out by a screen reader when it changes.
- `tone` at `ui.title`, `ui.bar`, `ui.header`, `ui.line`, `ui.section` and a fact, `badgeTone` at a card, and `strong` at a cell. A bar or a line shows one sign at its beginning, and its texts take the colour.
- A screen reader says the sign of every tone, such as "Warning", so a text needs no word for it.
- `ui.menu` and `ui.image` stand in a `ui.line`, `ui.progress` and `ui.image` in a `ui.bar`. A picture there is as high as a line of text.
- `shortcut` at `ui.select`, `ui.filter` and `ui.link`: the keys put the focus there, or open the page of the link. `focus(key)` finds a filter, too.

### Changed

- A `ui.row` takes any part, without a `ui.column` around it.
- A `ui.filter` without choices is left out of the screen, where the drawing failed before. More than seven choices are taken, too, and the log advises `ui.select`.
- `units` and `atLeast` are rounded to halves, and the log says so; 1.3 failed the drawing before. Below 1 and above 200 it still fails.
- A card may have more than 12 facts, a row of a table more than 12 `actions`, and `level` in a tree may go deeper than 8; the indent ends at 8.
- A `ui.dialog` may stand in any part: fdash shows it in front of the screen from there, where it was left out before.
- In tests `focus(key)` finds what fdash finds: with an open dialog only what is in it.
- Deprecated: `style` of `ui.text`: write `tone: "quiet"`, `strong: true` or `announce: true` (it was `"status"`). The old words still work.

## 0.7.0 - 2026-12-28

Made for plugin API 0.7.0.

fdash runs only plugins made for plugin API 0.7: build yours with this SDK and set `api` in its manifest to `^0.7.0`. Until the user updates it, fdash refuses it with the reason and keeps its data, its settings and its jobs that wait.

One key works differently: Ctrl+Enter in a one-line text field with `onSubmit` presses the button with `shortcut: "done"` where the screen has one, and no longer submits the field. Without such a button it submits as before.

### Breaking changes

- An element with a value gets it after its options: `ui.checkbox("Wrap").bind(state)` or `ui.checkbox("Wrap").value(x).onChange(handler)`. `ui.checkbox("Wrap", x, handler)` is gone, and so for `textField`, `numberField`, `select` and `filter`.
- `savedState` takes states: `savedState({ step: state("source") })`.
- `autoFocus` of a text field is gone. Give the field a `key` and call `focus(key)`.
- **A screen without `header` has none; write the title:** `ui.header([ui.title("Books")])` in the list of the view, in a viewer `ui.header([ui.title(file.displayName)])`. fdash wrote the name above every screen before. Only a window of its own still has it there by itself.
- `rare: true` at a button is `show: "never"` in a `ui.menu` now, and only what stands in a `ui.menu` hides when there is little room.
- **Every `ui.bar` that hid its last buttons in "More" wraps onto a second line now.** To have them hidden as before, put them into a `ui.menu`, which can also stand in the place of the bar, directly in the screen. Its dots are called by its `label`, "More" without one.
- For tools that read the description of a screen: the header is a field of its own of the element `screen` (`header`, the id of a `bar`) and is not among its `children`, so whoever walks the tree goes there too.
- The main button of a bar was always kept in sight. In a `ui.menu` it needs `show: "always"` for that now.
- `ui.toolbar`, `ui.footer` and `ui.split` are gone. A toolbar is a `ui.bar`, a footer a `ui.bar` or a `ui.line` at the end of the screen (take a `ui.bar` when it holds a main button, as a line cuts off what does not fit), and a split a `ui.row` with `ui.details(title, parts, onClose, { of, open })` in it.
- The fields of the old details: `key` is `of` now, `title`, `parts` and `onClose` are arguments, and `actions` and `open` are options as before. The type `Details` is gone; `DetailsOptions` has what is left. A screen with a `split` changes like this:

  ```ts
  // before
  ui.split([table], book && { key: book.id, title: book.title, parts, actions, open: isOpen, onClose: close }, {
    empty: "Choose a book",
  });
  // now
  ui.row([
    ui.column([table]),
    ui.splitter(),
    book
      ? ui.details(book.title, parts, close, { of: book.id, actions, open: isOpen })
      : ui.column([ui.text("Choose a book")], { hides: true }),
  ]);
  ```

- What `split` did by itself you say now: `ui.column([ui.text("Choose a book")], { hides: true })` in the row, while there are no details, stands where `empty` stood, and `shares` of the parts replaces `share: "less"` and `"more"`.
- Details stand beside the rest where both have 12 units of room, so from about 33 rem with a mouse, and cover the whole screen where they do not; `split` needed 64 rem and covered only its own part. `atLeast` of the parts asks for more.
- A border can be moved only with a `ui.splitter`, and stays where the user put it as long as the tab is open. To keep it for good, bind it to a state of `remembered`; the border of a `split` was kept in the browser, and those places are lost.
- `t.files.read(path, range)` is gone: `t.files.open(path, entry).stream(range)`, with the `entry` that `stat` or `list` told.
- The host functions `files.read` and `source.read` are gone from the plugin API; the SDK reads with `files.readFile`. This is for plugins that call the API without the SDK.
- `fileReader` is gone, as an opened file does its work: `t.files.open(path, entry)`. `GivenFile` replaces the types `VfsSource` and `RenditionSource`.
- `read` of a `FileReader` answers fewer bytes at the end of the file, where it failed before, and its `size` may be absent, as an archive does not always tell it.
- In a described screen `undo`, `redo` and `done` mean exactly their keys: Ctrl+Shift+Enter is no longer `done`, Ctrl+Shift+Y no longer `redo` (Ctrl+Shift+Z still is), and none of them comes with Alt held. Ctrl+Z on a disabled button with `undo` does nothing, where it took back the last job of fdash.

### Added

- States: `state(...)` holds a value that an element changes by itself with `.bind(state)`; `get()` reads it and `set(value)` changes it. A filter may offer only some of what its state can be, and a choice that is `undefined` is left out.
- `remembered({ ... })` names the states that fdash keeps for the user on the server, for computers and phones apart, until the user takes "Reset the view".
- Shortcuts of screens: `contributes.screens[].shortcuts` in the manifest, `shortcut` at a button or a check box, and `shortcuts` beside the view for keys that belong to no element. The user can change the keys in the settings. Two shortcuts of one screen, viewer or page with the same first key are refused.
- A viewer may be a described screen instead of a web page: `contributes.viewers[].screen` in the manifest and `viewerScreen` in the SDK. It gets its file and the files around it in the list of the user, and shows another one with `viewer.show`. `page` and `mobile` are not needed then. What the user did to the file before without having seen the next one is refused and told, except in elements bound to a state of `remembered` and with buttons that may only step.
- `repeats: true` at a button or a shortcut of a described screen lets a held key press it again and again. Without it a held key counts once.
- `repeats: true` beside `onSubmit` of a text field of a described screen lets a held Enter submit it again and again. An Enter with a modifier that a shortcut of the screen has, such as Shift+Enter, is the shortcut's in a field too; any other Enter is the field's as before. The options of such a field are `RepeatedFieldOptions`; `TextFieldOptions` can be extended as before.
- Shortcuts of viewers and pages, named in the manifest too: `page.onShortcut(name, handler)` says what they do, and `showShortcut` shows their keys at a button.
- `shortcut` at a `textField` or `numberField` of a described screen: its keys put the focus into the field and select its text at once, also while the plugin is busy or away. A handler with `focus(key)` is for a field that is not there yet.
- `focus(key)` puts the focus into a field of a screen, unless the user is typing in another one.
- A described screen can be arranged: `ui.row`, `ui.column`, `ui.bar`, `ui.line`, `ui.panel`, `ui.details` and `ui.spacer`, with sizes in units. A bar that lacks room wraps onto a second line. `ui.byRoom` gives another arrangement for little room, and `ui.splitter` lets the user move a border; a double click puts it back to where it began, also when it is bound to a state.
- `ui.menu([...])`: actions in a row that go behind "…" where they lack room, in a bar, in the header or anywhere on the screen. `show` of an action says that it is always seen (`"always"`) or only behind the dots (`"never"`), and `ui.separator()` is a line between two groups there.
- `ui.header([...])` fills the header of the tab: `ui.title(name)`, a `ui.spacer()`, menus, fields and whatever else a bar takes.
- `icon` at a button is a word of a fixed list such as `"search"`: in a `ui.menu`, and at the title of details or a section, the button shows as that icon alone, elsewhere the icon stands before the label. A check box may have one too, and `open` says that what the button opens is open now.
- One way to read files: `t.files.open(path, entry)` in tasks and operations, and the `source` of a provider or a rendition, have `name`, `size`, `read(offset, length)` for a part and `stream(range)` for all of it. When the type of `entry` has a size for certain, that of the file has it too.
- `openFile(path)` in a described screen, with `size`, `modifiedAt`, `read`, `stream` and `onChange(listener)`, which hears that the file grew, was replaced, vanished or came back. fdash looks at the file only while the user sees the screen.
- `openText(file)` gives the text of an opened file, whatever its encoding is: `for await (const { number, text } of openText(file).lines())`, and `encoding`. fdash decodes it, as the text viewer does, also Windows-1250 and ISO-8859-2; `openText(file, { encoding })` names the encoding.
- `ui.textView(view, { label })` shows a text of any size in a screen: a file it opened, or a text of your own from `openText("...")`. `textView(text)` makes the view, which says the place, the selection and how the search goes, and has `findNext`, `goToLine`, `select` and the like. `wrap`, `lineNumbers`, `follow` and `search` take a value or a state. fdash scrolls, searches and follows the text itself, also while the plugin is busy, and says "Loading…" while a text takes long to come. `breakLinesAfter` says from how many bytes on a line is broken, 2,048 without it. Where the encoding is in doubt, the user can choose another one above the text.
- `encoding` of `ui.textView` takes what the user chose in a `ui.select` of `encodings()`, so that a screen offers the choice where it likes; fdash then draws no choice above the text. `text.isEncodingGuessed` says when fdash is not sure, and `encodingName(encoding)` is what an encoding is called.
- `ui.textPlace(view)` says where the user is in such a text ("40 %, 12 MB", or the line at the top), and keeps up with the scrolling without the plugin.
- `view.findNext`, `findPrevious`, `stopSearch` and `goToEnd`, given to a button or `onSubmit` as they are, are done by fdash itself, also while the plugin is busy.
- `s.saveSettings({ ... })` in a described screen saves settings of its plugin, for the device it is open on. Secrets stay the user's.
- The test harness: `openScreen` has `shortcut`, `moveSplitter`, `changeFile`, `remembered` and `settings`, `seeText` says how a view of a text is, and its option `room` chooses the arrangement of `ui.byRoom`. What the header has is listed with all else. With your manifest the harness gives the settings their defaults and refuses those it does not declare.

### Changed

- `ctx.settings()`, and `s.settings()` in a screen, answer the defaults of the manifest for settings that nobody changed, where the field was missing before. A stored value that the manifest does not allow any more is left out.
- A filter without any choice is refused with an error that names it. Until now the screen ended without saying which one it was.
- A shortcut, or an Enter in a field, does nothing while details lie over the button it is for, as it does under a dialog. It pressed a button that nobody saw.
- What is not drawn, in a folded section or in details that are left out, is passed over: shortcuts, Enter in a field, `done` and the digits of cards take another element that shows, and a shortcut your handler of that name.
- The Enter of the keypad counts as Enter for shortcuts, unless one has `NumpadEnter` itself, and a shortcut on Ctrl+Enter that the screen or page does not have now no longer hides `done`.
- The `header` of a page with `fdash-page.css` is 1 px higher: as high as fdash's own bars, except in the comfortable density, where those are higher.
