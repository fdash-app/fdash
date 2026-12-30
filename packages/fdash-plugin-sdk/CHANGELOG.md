# Changelog of fdash-plugin-sdk

What changes for people who write plugins of fdash in Rust: the crate, and what fdash does with a WebAssembly plugin. The SDK in
TypeScript, with which the pages of a plugin are written too, has
[its own changelog](https://github.com/fdash-app/fdash/blob/main/packages/plugin-sdk/CHANGELOG.md), and what users notice is in
[the changelog of fdash](https://github.com/fdash-app/fdash/blob/main/CHANGELOG.md), also what came for plugin authors up to
fdash 0.13.0. The style is that of [Keep a Changelog](https://keepachangelog.com/en/1.1.0/).

The version of the crate counts its own changes. Each section names the version of the plugin API it is made for, where the
`api` range of your manifest starts. Until 1.0 a breaking change raises the middle number (0.7.0) and all else the last (0.6.4).

## Unreleased

Made for plugin API 0.7.2.

A plugin built with an earlier version 0.7 of this crate runs on without a change or a build. With this one set `api` in the manifest to `^0.7.2`; an older fdash refuses the plugin then.

### Added

- **A field for the name of a new entry** in the form of a command: a text field with `"format": "entryName"`. fdash checks the name in the command's folder as New folder does, says at once when it is taken and does not send such a form.
- **`shows` at a plan**: an optional path. When the job of the plan is done, the cursor of the panel that asked goes to that entry, also when the step was skipped because the entry was there.
- **Changes without the preview**, when the owner allows it: `"permissions": { "changes": "direct" }` in the manifest and `submit_plan(plan).directly()` for each plan, from commands, tasks and screens. A plan that deletes files or replaces them unasked is always previewed. See "Changes without the preview" in the [guide](https://github.com/fdash-app/fdash/blob/main/docs/plugins.md).
- A command of your manifest can have a `shortTitle`, shown inside the submenu of its category ("New" and then "Text file"); everywhere else the whole `title` shows.
- The category `new` is one of fdash's own, for commands that make something new. "New folder" is in it.
- **Editors:** a manifest can name `contributes.editors`, each with a `screen`, found and chosen as viewers are. The user opens one with "Edit" (F4) or "Open with"; it takes a viewer's place in the same tab, at the same place in a text.
- **`ui.text_edit`, a text to edit:** `text_edit(&open_text(&file))` and `ui.text_edit("Notes", &self.edit)`. fdash keeps what is typed over a crash and a restart, undoes it, saves the file, marks the tab, asks before it closes and never writes over somebody else's change. The plugin gives `self.edit.save()`, `undo()` and the like to its buttons with `.does(...)` and hears facts such as `is_changed()`, never the text. With `.replacement(&self.with)`, `replace()` and `replace_all()` replace what is searched, and `replaced()` says how many. In a test: `see_edit`. See "Texts to edit" in the [guide](https://github.com/fdash-app/fdash/blob/main/docs/plugins.md).

### Changed

- `Plan` has the fields `direct` and `shows`. Where you write one out, add `direct: None, shows: None`.

## 0.7.1 - 2026-12-29

Made for plugin API 0.7.1.

A plugin built with 0.7.0 of this crate runs on without a change or a build. With this one set `api` in the manifest to `^0.7.1`; an older fdash refuses the plugin then.

### Added

- **What things mean is said with three words that go together:** `ui.text("Saved").tone(Tone::Success).strong().announce()`. `strong` counts more than what is around it, and `announce` is read out by a screen reader when it changes.
- `.tone(...)` at `title`, `bar`, `header`, `line`, `section` and a `Fact`, `.badge_tone(...)` at a `Card`, and `.strong()` at a `Cell`. A bar or a line shows one sign at its beginning, and its texts take the colour.
- A screen reader says the sign of every tone, such as "Warning", so a text needs no word for it.
- `menu` and `image` stand in a `line`, `progress` and `image` in a `bar`. A picture there is as high as a line of text.
- `.shortcut(name)` at a `select`, a `filter` and a `link`: the keys put the focus there, or open the page of the link. `Self::focus(key)` finds a filter, too.

### Changed

- `title` and `line` answer a value that takes the tone. A closure with parts may still end with them as before (`ui.header(|header| header.title("Books"))`), but a function of yours without a result that ends with one, such as `view`, needs a `;` after it.
- A `row` takes any part, without a `column` around it.
- A `filter` without choices is left out of the screen, where the drawing failed before. More than seven choices are taken, too, and the log advises `select`.
- `units` and `at_least` are rounded to halves, and the log says so; 1.3 failed the drawing before. Below 1 and above 200 it still fails.
- A card may have more than 12 facts, a row of a table more than 12 actions, and `level` in a tree may go deeper than 8; the indent ends at 8.
- A `dialog` may stand in any part: fdash shows it in front of the screen from there, where it was left out before.
- In tests `focus(key)` finds what fdash finds: a filter, too, and with an open dialog only what is in it.
- Deprecated: `.quiet()` and `.status()` of a text: write `.tone(Tone::Quiet)` and `.announce()`. The old ones still work.

## 0.7.0 - 2026-12-28

Made for plugin API 0.7.0.

fdash runs only plugins made for plugin API 0.7: build yours with this crate and set `api` in its manifest to `^0.7.0`. Until the user updates it, fdash refuses it with the reason and keeps its data, its settings and its jobs that wait.

### Breaking changes

- `OpenFile` is the one way to read a file: `OpenFile::at` in a task or an operation, `of_mount` for an archive and `of_rendition` for a rendition. The module `source`, `edits::HostFile` and `files::read` are gone.
- The interface `source` and the function `read` of `files` are gone from the WIT; `read-file` reads both. This is for components that use the WIT without the crate.
- `size` of a `FileReader` answers an `Option`, as an archive does not always tell it, and `read` answers fewer bytes at the end of the file, where it failed before.

### Added

- Screens that fdash draws: the module `screen` with the same elements, tables, tasks, files and dialogs as the SDK in TypeScript, and the interface `screens`. What is written differently is in the README.
- `State` holds a value that an element changes by itself with `.bind(&self.name)`. A double click on a border that is bound to one puts it back to what the state began with.
- A screen is arranged with `row`, `column`, `bar`, `line`, `panel` and `details`. Details stand beside the rest where both have 12 units of room, so from about 33 rem with a mouse, and cover the whole screen where they do not; `.at_least(...)` of the parts asks for more. A column with `.hides()` in the row, while there are no details, says what to choose where there is room for it.
- `ui.header(|header| ...)` fills the header of the tab: `header.title(name)`, a `spacer`, menus, fields and whatever else a bar takes. A screen without `header` has none; write the title. In the description of a screen it is a field of its own (`header`, the id of a `bar`) and not among the `children`, for tools that walk the tree.
- `Self::menu(|menu| ...)` makes a menu, and `.menu(...)` of a bar, the header or the screen puts it there: actions in a row that go behind "…" where they lack room. `.show(Show::Always)` keeps one in sight, the main button too, `.show(Show::Never)` has it only behind the dots, and `menu.separator()` is a line between two groups there. A bar itself hides nothing and wraps onto a second line, so take a menu in its place, directly in the screen, where the last buttons should hide. The dots are called by the `label` of the menu, "More" without one.
- `.icon(Icon::Search)` at a button shows it as that icon alone in a menu and at the title of details or a section, and before its label elsewhere. A check box may have one too, and `.open(is_open)` says that what the button opens is open now.
- A border can be moved with a `splitter`, and stays where the user put it as long as the tab is open. To keep it for good, bind it to a State that `fn remember` answers.
- `fn remember` answers what fdash keeps for the user on the server, for computers and phones apart, until the user takes "Reset the view"; `cx.remembered()` reads it.
- `fn saved_state` answers what the tab keeps for the next time the screen opens, `None` for nothing; `cx.saved_state()` reads it. If a screen reads it but has no `fn saved_state`, the log says so when the screen opens for the first time, and what was saved stays.
- Shortcuts of screens, viewers and pages, named in the manifest: `.shortcut(name)` at a button or a checkbox, and `fn shortcuts` for keys that belong to no element. The user can change the keys in the settings. Two shortcuts of one screen, viewer or page with the same first key are refused.
- `cx.open_file(&path)` in a screen opens a file to read, and `on_change` of it hears that the file grew, was replaced, vanished or came back.
- `cx.viewer()` in a screen that the manifest names for a viewer (`contributes.viewers[].screen`): its file, the files around it in the list of the user, and `show`, which goes to another one. The States of `cx.saved_state()` begin anew with each file, so such a screen may save nothing else than States; otherwise it does not open and the error names the field. What the user did to the file before without having seen the next one is refused and told, except in elements bound to a State of `cx.remembered()` and with buttons that may only step.
- `.shortcut(name)` at a text or number field: its keys put the focus into the field and select its text at once, also while the plugin is busy or away. A handler with `Self::focus(key)` is for a field that is not there yet.
- `.repeats()` at a button or a shortcut lets a held key press it again and again. Such a button has no `confirm` and no `danger`.
- `.repeats()` after `.on_submit(...)` of a text field lets a held Enter submit it again and again. An Enter with a modifier that a shortcut of the screen has, such as Shift+Enter, is the shortcut's in a field too; any other Enter is the field's. The Enter of the keypad counts as Enter, unless a shortcut has `NumpadEnter` itself.
- `cx.save_settings(...)` in a screen saves settings of its plugin, for the device it is open on. Secrets stay the user's.
- `open_text(&file)` gives the text of an opened file, whatever its encoding is: `text.lines()`, `lines.next().await?`. fdash decodes it, as the text viewer does, also Windows-1250 and ISO-8859-2; `open_text(&file).read_as(encoding)` names the encoding.
- `ui.text_view(label, &view)` shows a text of any size in a screen: a file it opened, or a text of your own from `open_text("...")`. `text_view(&text)` makes the view, which says the place, the selection and how the search goes, and has `find_next`, `go_to_line`, `select` and the like. `.wrap`, `.line_numbers`, `.follow` and `.search` take a value or a state. fdash scrolls, searches and follows the text itself, also while the plugin is busy, and says "Loading…" while a text takes long to come. `.break_lines_after` says from how many bytes on a line is broken, 2,048 without it. Where the encoding is in doubt, the user can choose another one above the text.
- `.encoding(&self.encoding)` of a text view takes what the user chose in a select of `encodings()` (a `State<ReadAs>`), so that a screen offers the choice where it likes; fdash then draws no choice above the text. `text.is_encoding_guessed()` says when fdash is not sure, and `encoding_name(encoding)` is what an encoding is called.
- `ui.text_place(&view)` says where the user is in such a text ("40 %, 12 MB", or the line at the top), and keeps up with the scrolling without the plugin.
- `.does(self.view.find_next())` at a button, or at a text field for Enter, lets fdash do it itself, also while the plugin is busy. So it is for `find_previous`, `stop_search` and `go_to_end`.
- The feature `testing`: `open_screen` opens a screen in a test, without fdash. `Error::with_code` makes the error that fdash would answer there.

### Changed

- `settings::get` answers the defaults of the manifest for settings that nobody changed, where the field was missing before. A stored value that the manifest does not allow any more is left out.

### Fixed

- A plugin that stops waiting for a file before fdash has opened it no longer uses up one of the files it may read at once.
