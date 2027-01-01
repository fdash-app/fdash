# Changelog of fdash

What changes for people who run and use fdash: the server with its web app, released as a Docker image. The desktop
app has [its own changelog](https://github.com/fdash-app/fdash/blob/main/apps/desktop/CHANGELOG.md). What only plugin
authors notice has stood in the changelogs of the SDKs since 0.13.0, for
[TypeScript](https://github.com/fdash-app/fdash/blob/main/packages/plugin-sdk/CHANGELOG.md) and
[Rust](https://github.com/fdash-app/fdash/blob/main/packages/fdash-plugin-sdk/CHANGELOG.md). The style is that of
[Keep a Changelog](https://keepachangelog.com/en/1.1.0/). Until 1.0, a new minor version (0.10.0) has new features and may
break things, which "Breaking changes" then names first; a new patch version (0.9.1) only fixes.

## 0.17.0

### Breaking changes

- **fdash is no longer told which folders to show: take `[[roots]]` out of `fdash.toml` and `FDASH_ROOTS` out of your Compose file** (`desktop.drives` too). With `[[roots]]` left in the file fdash does not start. In Docker it shows every folder mounted into the container, read-only where it is mounted `:ro`; mount a folder at `/data/media` and it keeps the id `media`, so its bookmarks and tabs stay. Without Docker it shows every drive of the machine that its user may read, so run it as a user with the rights you want, or use the image.

- For programs that use the API of fdash: its version is 8.0. `POST /jobs/drafts/:id/add` is gone, and `POST /jobs/drafts` removes your earlier copy or cut that was not pasted; make one draft that holds all the items.

### Added

- A disk you plug in (a USB stick or disk, a memory card) appears by itself in the overview, in the places, in the folder picker and on the page "Locations", and goes when you take it out, without reloading (a card changed in a card reader and a new network drive on Windows show when you come back to the window). It has an icon of its own. A bookmark, location, tab or home folder on it belongs to that disk, whatever letter or folder it gets next time; without the disk it says that it is not connected, and never shows another disk that got its letter. One that you stored earlier by the letter of a stick is no longer found: make it again. On Linux without Docker, each mounted disk is listed beside the file system, as a drive is on Windows.
- fdash finds its folders and disks by itself, and each user chooses what they see first. Settings have a page "Locations": "Add location" picks any folder, also one deep in a mounted folder or drive, and lists it under its name; rename it, hide it (also "Hide" in its menu) or remove it, which touches no file. A mounted folder or drive can be renamed and hidden the same way. A location is a link: opening it shows the real folder, and nothing can delete, move or rename that folder from the list. Hiding disconnects nothing: bookmarks, tabs and jobs go on working. Without anything to show, fdash says that nothing is mounted and what to do.

### Changed

- A link (symbolic link or junction) works like what it leads to, wherever that is, also on another disk, on a network share or outside the folders fdash shows: a linked folder stands among the folders, opens and takes files; a linked file opens. Deleting, renaming or moving touches only the link. Whoever can put a link into a folder fdash shows can point it at anything fdash may read, so what you mount into the container and the rights of the user fdash runs as are the limit. A link into a folder mounted read-only still cannot be written through. Where fdash runs on Windows, a link to something that is gone looks like what it was and says so only when opened.
- A shortcut (`.lnk`) to a folder that fdash shows has the folder icon, and opening it goes to that folder. For copying, renaming or deleting it stays the file it is. This works where fdash runs on Windows.
- A copy of a folder with links copies them as links; where no link can be made, they are left out with a warning.
- A new Copy or Cut replaces the last one, as in other programs: fdash no longer asks "New clipboard" or "Add to existing", and at most one copy or cut waits to be pasted.
- Where fdash runs on Windows, paths are shown, typed and copied as Windows writes them: `\C:\Users` in the path bar, `C:\Users` in its field and from "Copy path", so that a path pasted from Explorer opens the folder and one copied from fdash works there. On Linux nothing changes.
- For programs that use the API of fdash: `GET /roots` says the style of the paths (`windowsPaths`), and `GET /fs/typed` reads a typed path. A root of a disk says its `kind`, and the event `roots.changed` says that the roots changed.
- Holding Enter opens one folder or file, not one after another: press it again for the next.
- While the list has its column of extensions, the name of a file is shown without it: `report` and `txt` instead of `report.txt` and `txt`. Where the column is gone, as in a narrow panel or on a phone, the name is whole, and renaming always has the whole name. Folders keep their whole name.
- The mark of keyboard focus is much quieter: a thin line instead of a thick ring with a gap, the border of a text field in the accent colour, and in menus the highlighted item with a thin grey outline.
- Copy and then Paste in the same folder makes a copy beside the original: `report - Copy.txt`, then `report - Copy (2).txt`. Cut and Paste there, and the Copy dialog into the same folder, are refused as before. For programs that use the API of fdash: `POST /plans/transfer` takes the optional `copyIntoOwnFolder`.
- A menu that you close gives the keyboard back to where it was before you opened it. After a right click on a tab, or a click on the app menu, the arrow keys move in the file list again at once.
- A click on the folder shown in the path bar, the strong one, drops the deeper folders it keeps after going up.
- A folder opens with the cursor on `..`, so Enter goes straight back up. To act on a file, move to it or mark it: until then Copy, Move, Delete and Rename are greyed out, also on a phone.

### Fixed

- Several changes of one list made quickly one after another, such as clicking bookmarks on and off, are all saved; one of them could be lost with an error.

## 0.16.0 - 2026-12-30

### Added

- "New" in the menu of a folder's files, and on the action bar of a phone, offers "Folder" and "Text file". "Text file" asks for a name and makes an empty file with exactly that name; it says at once when the name is taken or cannot be used. It comes with the built-in plugin "Text editor". After either of the two the cursor is on what was made.
- A plugin can ask to change files without showing you the list of changes first. The question before the install names it ("Change your files without asking first"), an update that adds it marks it as new, and a switch on the page of the plugin in the settings takes it back at any time: then every change is shown before it runs, as before. Deleting, overwriting without a question and changing a file with several names (hard links) are always shown first.
- A file can be edited with "Edit" (F4) with the built-in "Text editor" or with an editor of another plugin. Ctrl+S saves, and on a phone Save is a button at the top; find, replace (Ctrl+H; one at a time or all at once, which one undo takes back), go to line, wrap and "Change to UTF-8" are there too. The editor takes the viewer's place at the same line, and "Open with" lists viewers and editors apart. fdash keeps what you type from the first letter on, also over a crash, a restart or a lost connection, undoes it over saves, and asks before a tab with unsaved changes closes. When another program changed the file meanwhile you choose between the new version and your text; nothing is overwritten unasked. Texts up to 256 KiB can be edited; a larger one, or one that cannot be changed where it is, opens to be read and says why.
- A setting "Size of items" (Files and tabs, Lists): "Smallest" makes the rows of file lists about as low as those of Total Commander, with a smaller text, so more files fit on the screen. "Small", the default, is the size as before. It applies with a mouse; with a finger nothing changes.
- While files have unsaved changes, the app menu offers "Unsaved changes": the list of them, each to open or, after a question, to discard.
- For programs that use the API of fdash: its version is 7.1. fdash can keep the unsaved changes of a file and save them by a job (`/changed-files`), as the coming editors will. They survive a restart; `keepDays` under `[changes]` in `fdash.toml` says for how many days fdash keeps those that nobody goes on with (30). Listings and entries also say what a symbolic link leads to (`symlink.targetKind`, `kind` of a link in the parts of a listing).

### Changed

- A symbolic link behaves as what it leads to: a link to a folder stands among the folders, opens and takes dropped and pasted items; a link to a file has the icon of its type and opens in a viewer (in the editor only to be read). A small arrow on the icon marks a link. Copy, move, delete and rename still act on the link itself. Opening a link that leads nowhere fdash can go says so.
- In a narrow panel the list keeps the names readable: whole columns leave as the room gets short (first Ext, then those of plugins, then Modified, then Size; the one the list is sorted by last of all) and come back as the panel widens. The column Modified is wide enough for a whole date.
- With "Show hidden" on, a hidden file or folder is told apart at a glance: its icon or picture is pale, and a screen reader says "hidden".
- "Rename" has another icon, a pen over a line, so it is no longer mistaken for "Edit".
- In the menu of a tab, "Open with another viewer" is now "Open with…", as it offers editors too.
- On Linux only the user that runs fdash can read its database `fdash.db`.

### Fixed

- The titles of the columns of a file list stand over what is in the columns, also in a list with a scrollbar; before they stood a little to the right.
- A new file that a plugin writes is on the disk before its job ends, so a power cut right after it does not lose the file.
- On Windows, hidden files and folders are those that Windows marks as hidden, as in the Explorer (AppData among them); a name that starts with a dot no longer hides an item there.
- Inside an opened archive nothing is hidden, also files whose names start with a dot.
- A plugin that crashed for the third time could be started once more while fdash was still switching it off.

## 0.15.0 - 2026-12-29

### Added

- A tab in a window of its own has its menu there: "Open with another viewer" changes the viewer in the same window, "Plugin settings" opens the settings of the plugin in the main window, and "Reset the view", "Attach back" and "Close tab" are there too. It opens from the icon at the start of the title bar, or by a right click on the bar.
- Plugins can say what more of a screen means, such as a title, a bar or a value with a warning. It shows as a sign and a colour, and screen readers read the sign out; until now they did so only for what is wrong in a table.
- You can try the next version before it is out: `ghcr.io/fdash-app/fdash:dev` is always the newest beta. Give it a data folder of its own, as no way leads back to an older version.
- About shows the commit beside the version.

### Changed

- A button of a plugin that opens its settings works in a window of its own, too: they open in the main window. Until now it only said that the tab has to be attached back.

### Fixed

- In the tables of plugins a text is no longer cut while the column beside it has room to spare, as on a phone.
- A dialog of a plugin shows wherever the plugin wrote it. Inside a row, a column or a section it was left out until now.
- When a task of a plugin fails or is cancelled whose progress shows in the line at the edge of its screen, the reason stands there. It was left out until now.

## 0.14.1 - 2026-12-29

### Fixed

- A selection that you extend over many lines of a large text no longer loses a part of itself when more of the text loads meanwhile. What was copied could be shorter than what you had selected, without a word.
- What you selected in a text is still selected when you come back to its tab.

## 0.14.0 - 2026-12-28

### Breaking changes

- If fdash runs behind a login, change what your proxy lets pass without one: it is the single prefix `/api/v1/public/` now. If you use the deployment example, replace the lines under `resources` of the rule with `policy: bypass` by `- "^/api/v[0-9]+/public/"`, as in `deploy/authelia/configuration.yml`. Until you do, the pages and viewers of plugins stay empty. The old addresses are gone. What is below the prefix is not public: fdash checks a signed key of its own in each request, and only the files of plugin pages, which hold no user data, need none.
- Plugins that you installed and that are made for an older version of the plugin interface do not run after this upgrade: fdash needs plugins made for the plugin API 0.7. "Plugins" shows "requires plugin API …" at each of them. Update them there, or upload a newer package. Until then their data and settings stay, and so do their jobs that wait: start or resume those after the update. The list of jobs says at each which plugin it waits for and why that does not run. The plugins that come with fdash are updated with it.

### Added

- Plugins can name keyboard shortcuts for the screens that fdash draws. They are in the settings under "Keyboard shortcuts" beside those of fdash, where you can change them, also for the phone alone, and give keys to those that begin without any. A button shows its keys in its tooltip.
- The keys of the PDF viewer and the image viewer are in the settings, too, where you can change them. Space, and the arrows in a picture, stay as they are.
- The keys that plugins recommend for their commands work: Alt+F5 packs into a zip, Alt+F9 unpacks here and Alt+Shift+F9 unpacks to a folder. They did nothing before. Menus show them, and the settings change them. A key that is taken is not given, and the settings say at the command why.
- The screens that plugins draw with fdash can remember how you like them, such as the width of a part or a switch: for you, on the server, for computers and phones apart. "Reset the view" in the menu of the tab takes one back, "Reset" on the page of the plugin in the settings all of them.
- You choose from which length on the text viewer breaks a line that is very long, also without Wrap: "Break lines longer than" on its page in the settings, from 2 KiB, as it was until now, to 16 KiB. A text that is open changes at once and stays at its place.
- For programs that use the API of fdash: its version is 7.0. In `GET /plugins` a viewer has either `page` or `screen`, so `page` may be missing.
- The text viewer shows files in Windows-1250 and ISO-8859-2 right, as older Czech or Polish ones are, beside UTF-8, UTF-16 and Windows-1252. You can always choose another encoding in the menu "…" of the viewer, and the tab keeps it; the line under the text says "guessed" when fdash is not sure. Where another plugin shows a text and does not offer the choice itself, fdash offers it above the text when the encoding is in doubt.

### Changed

- After a lost connection, fdash connects again as soon as your device says that the network is back, or you come back to the page (on a phone, say). Until now it first waited out its pause, up to half a minute.
- The bars and lines around the files have even heights now. With a mouse the path, the column titles, the status line and the function keys are a little lower, the tabs and the tools of a viewer a little higher; about half a file more fits on the screen. On a phone the path row and the line with the name of a viewer are lower, and the line with the count and Jobs is higher and easier to tap.
- Files open faster, texts on a phone and over a slow network most of all: the tab is there as soon as you tap, the file is read while fdash still finds out what it is, and a long text shows its first lines before the rest is laid out. A file whose content is not what its name says still opens in the right viewer, and you never see it in the wrong one.
- In the screens of plugins Ctrl+Enter presses the button that it belongs to, such as Save, also while you type in a field of one line that Enter submits. It submitted the field before.
- In the screens of plugins Ctrl+Z, Ctrl+Y and Ctrl+Enter count only as exactly these keys: with Shift or Alt held as well they do nothing, where they did the same before. Ctrl+Shift+Z still does again what you took back.
- The Enter of the keypad counts as Enter in every shortcut, such as one that you set to Alt+Enter, unless you gave the keypad's own to something else.
- Borders that you moved in the screens of plugins are back where they began. How long a new place is kept is up to the plugin.
- When a plugin crashes or the connection is lost, what it shows in fdash stays as it was: it is no longer faded, you can still scroll, type, also into the cells of a table, and close a dialog, and the plugin gets what you typed when it is back. Files dropped on it meanwhile are refused. If it cannot go on, the reason and "Retry" stand below it, not in its place.
- "Open with another viewer" and "Move to a new window" are in the menu of the tab (right click, a long press, or the menu key) and no longer in the header of a viewer or a plugin's page. The header of a screen that a plugin draws with fdash is up to the plugin, which may leave it out.
- The menu of a tab is shorter and divided into groups: closing several tabs is under "Close more", moving and copying to the other panel under "Move tab", saving and opening sets under "Tab sets". "Open with another viewer" is there for every file, also when no other viewer opens it: you can download it there too. "Plugin settings", on a tab that a plugin draws, opens the settings of that plugin. "Set as home" and the bookmark entries are only there when the tab shows a folder.
- The tooltip of a tab shows its whole name.
- In the tables of plugins the cursor is dashed while the other panel is the active one, as in the lists of files.
- The text viewer has no bar above the text any more, so the text has more room: "Find" and "Go to" (it was "Line…") are icons beside the name of the file, where a second press closes what they opened, and "Wrap", "Follow", "Numbers" and the encoding are in the menu "…" there. The size, the encoding and the line stand under the text. "Find", its text and "Follow" are there again after a reload. Its keys are in the settings under "Keyboard shortcuts", where you can change them. "Wrap" and "Numbers" are remembered for computers and phones apart; they are no longer in the settings of the plugin and begin with their defaults, and a text that is open already in another tab does not change with them. Texts that are open while you upgrade begin at their beginning once.
- "Follow" in the text viewer goes on when the file is missing for longer than ten seconds, and shows it again once it is back. From the tenth failed look on it says why the file cannot be read, with "Retry". It gave up before.

### Fixed

- fdash can be installed as an app behind a proxy with a login, such as the deployment example, on the first visit too. The browser asked for the manifest of the app without the cookie of the login and got the login page. Your proxy needs no rule for it.
- Files that another app shared with fdash and that you did not want, or that are uploaded already, are not asked for again when you load the page again right after it. The address of the page no longer keeps `?share=…`.
- A job that waits for a plugin which is switched off, removed or refused is not lost any more. Resume and Start say which plugin does not run and why, and leave the job as it is; a job that waited for its turn no longer fails when fdash starts, and one that waits for Start, or a clipboard with something from an archive, does not expire meanwhile. When the plugin runs again, the job can go on. Switching a plugin off while fdash runs still cancels its jobs that run or wait for their turn.
- "Select all" in the menu of the browser, as after a long press on a phone, selects only what the screen of a plugin shows and no longer the words of fdash around it.
- Selected text is easy to read in both themes. In the dark one it was dark on blue.
- The line numbers of a large text are right everywhere in it. Beyond the first 1,000 lines or so they began again at 1, while the number in the bar was right.
- The bottom of letters such as "g" is not cut any more in buttons, tabs and the names of files on a phone.
- A key of a viewer or of another screen of a plugin, such as Ctrl+F, works also when you press it before the screen is there. It went to the browser, or was lost.
- When you keep Enter pressed while you open a file in a viewer whose plugin still starts, it no longer presses a button in the header of the viewer.
- In the screens of plugins a shortcut or an Enter in a field no longer presses a button that details lie over, or that does not show, as in a folded section. Ctrl+Enter and the digits of cards take the main button and the cards that you see.
- You stay in the list when you go back to it before fdash knows what a file is. When the file was open already and its content is of another type by now, the viewer for it opened over the list all the same.
- The settings of a plugin can be saved again after an update of the plugin that no longer allows a value you had chosen. Until now every change of another setting was refused because of it.
- A picture whose name has the ending of a text or a PDF, such as `photo.txt`, is shown in the image viewer. It opened there, but nothing was drawn.
- In a window whose title bar holds the tabs, used with a finger, the tabs no longer reach over the path below them.
- With a finger a tap on the lower part of the path no longer sorts the list by a column.
- While a plugin is being installed, Cancel and Escape do nothing: they closed the question, and the plugin was installed all the same. When fdash does not answer for 10 seconds, they close the question, and the list of plugins tells what became of it. When only the answer got lost on the way, fdash finds that out and no longer calls the install failed.
- Shortcuts with a digit work on keyboards that type digits with Shift, such as Czech and French ones: there Shift+0 is 0, and Alt+Shift+1 is Alt+1, as the key without Shift was already. A shortcut that you set with Shift and a digit on such a keyboard has to be set again.
- On keyboards whose digit keys type signs without Shift, such as Czech and French ones, a shortcut with such a sign goes before the one with the digit: + on a Czech keyboard zooms a picture in, where it showed the actual size. In the settings such a key is recorded as its sign; press it with Shift to record the digit.
- The keypad without Num Lock is Home, End, Page Up, Page Down, the arrows, Insert and Delete for shortcuts, too, in lists and everywhere else. A shortcut that you set with such a key has to be set again.
- Menus and the function key bar show no key that runs something else, because you gave it to another command.
- The text viewer no longer asks the server for ever when a search has very many matches in view.
- The text viewer no longer shows parts of two files together when a file is replaced while it is read, and no longer takes a file that only grew, such as a log, for another one ("The file has changed.").
- The text viewer no longer shows old text beside new after Retry, when a file was replaced and the next read of it failed.
- While you follow a file that is missing for a moment, the text viewer no longer hangs when you go to another place in it, such as its beginning or a line.
- The text viewer follows a file that is written all the time, such as a busy log: it asked for it without a pause and showed nothing new for a while.
- The text viewer no longer keeps the browser busy when you come back to a place whose line numbers could not be counted.
- The text viewer no longer keeps the browser busy when a large log that you follow with line numbers is emptied.
- In the screen of a plugin, when all text of a field in the details is selected and the details change to another row at that moment, the text stays selected, so what you type replaces it.
- Deployment example: viewers and pages of plugins can show pictures made by fdash, search a text and number its lines behind Authelia, too.
- When the screen of a plugin changes while it asks you something before a button, such as "Delete a?", your answer no longer goes to what took the place of that button. The question closes and fdash says that nothing was done.
- When a plugin starts again while you are far down in one of its tables, the rows in view come back; they stayed empty until you scrolled.

## 0.13.1 - 2026-12-28

### Fixed

- **Security:** behind nginx with Authelia, a request with a crafted address could reach fdash without a login, because the two read the address differently. fdash now refuses every request whose address holds an unescaped `#`, which no browser sends. If nginx stands in front of your fdash, update; if you cannot yet, let nginx refuse such requests with the line under "Security model" in the README. Caddy, as in the example of the README, escapes the `#` and is not concerned, nor is the desktop app.
- **Security:** a rule for Authelia in the example of fdash let more requests pass without a login than the files of plugin pages it was meant for. This concerns you if you use the rules of the example, with any reverse proxy. Updating fdash is enough: it now refuses these requests itself. Please correct the rule in your `authelia/configuration.yml` too: `- "^/api/v1/plugins/[^/?]+/[^/?]+/assets/"`. If you call the API with your own scripts: a `/` in the query of a plugin's route has to be written as `%2F`, as fdash does.

## 0.13.0 - 2026-12-27

### Breaking changes

- The text viewer needs WebAssembly, which the policy of fdash (`Content-Security-Policy`) now allows with `'wasm-unsafe-eval'` in `script-src`; `eval` stays forbidden. You only have to do something if your reverse proxy sets a policy of its own for fdash that limits scripts: remove it, as the README recommends, or add the same word to it. Otherwise texts do not open.

### Changed

- fdash itself, viewers and other pages of plugins open faster over a slow network: their code is sent compressed, to about 40 % of its size.
- For plugin authors: the test harness and `npm run package` now refuse a manifest that fdash would refuse, such as an id without the plugin's prefix, a command that opens a page nobody declares, a missing capability, one that fdash does not offer or a broken `when` clause. Until now such a plugin passed its tests and failed when you installed it.
- The text viewer opens texts of about a megabyte faster, on a phone most of all, and is a part of fdash itself now instead of a page of its plugin. Its file types, its settings and the switch that turns it off stay where they were.
- "Select all" in the text viewer takes the whole file, not only the part that is loaded.
- More than 2 MiB cannot be copied at once from the text viewer, and it says so. Before, it copied the part that was loaded.
- The text viewer writes the size of a file as the file list does (566 KiB, not 566.4 KiB).
- What you type into a field on a phone or tablet has at least 16 px, so that an iPhone does not zoom the page into the field.

### Fixed

- A picture that a plugin stored for one of its screens can no longer stop fdash: an SVG among them is not drawn, as a small one could keep the browser at work for minutes. For plugin authors: put SVG files into the package's `assets/`, and store pictures as PNG, JPEG or WebP.
- Shortcuts with a letter follow the letter on your keyboard: Ctrl+Z is the key labelled Z also on Czech, German and French keyboards, where it was the key labelled Y or W. A keyboard without Latin letters keeps the places of a US one, as before. If you set a shortcut on a letter that your keyboard has elsewhere, it now needs the letter that the settings show.
- The text viewer calls a file binary when more than 1 % of the bytes at its start are control characters, or one is a zero byte, as fdash decides whether a file without a known ending is text. The viewer allowed 10 % before. Text in UTF-16 with a byte order mark is still text in the viewer only. A binary file keeps its encoding now, so a UTF-8 text with control characters shows its accents.
- A file whose ending belongs to two file types, such as `.ts`, gets its thumbnail in a list when a plugin makes one for either of them.

## 0.12.1 - 2026-12-27

### Fixed

- Installing a plugin and other buttons that send nothing but the request itself (removing or enabling a plugin, stopping a job) work behind reverse proxies that announce a body and then send none, as Zoraxy does. fdash refused such requests as "Malformed request".
- A request that fdash cannot read is refused with the reason, such as a body without a type or one that is too large. The log has the reason too, with the method and the route.
- When a plugin could not be installed after you confirmed it, the question stays open, says so and lets you try again. Before, you had to choose or download the package once more.

## 0.12.0 - 2026-12-27

### Breaking changes

- The configuration file is `fdash.toml` now. `fdash.yaml` is not read any more and nothing converts it: before you update, write its values into `/config/fdash.toml` by hand; the keys are the same. If you mount the file itself or set `FDASH_CONFIG`, change the name there too. fdash never touches the old file; as long as `fdash.toml` is missing, the log warns about it. Without roots fdash does not start, as before; `FDASH_ROOTS` and the other variables work as they did. Roots before:

  ```yaml
  roots:
    - id: media
      path: /data/media
      writable: false
  ```

  and now, with one `[[roots]]` for each:

  ```toml
  [[roots]]
  id = "media"
  path = "/data/media"
  writable = false
  ```

  Settings such as `jobs:` become a section `[jobs]` with `maxConcurrent = 4`, and a value `null` is left out. Write Windows paths in single quotes: `'D:\Media'`.

- Going back to fdash 0.11 needs a step by hand: it does not start any more once this version has run, because this version upgrades the job database (`fdash.db`) at its first start. Back up `/config` before you update; to go back, stop fdash and restore that backup.

### Added

- Undo of finished jobs: a job that moved, renamed or made folders or small files can be taken back, whether you started it or a plugin proposed it. Press Undo on the job's chip or in the list of jobs, or Ctrl+Z in a file list for the last job that can go back (if a newer one cannot, the preview says so). A preview first says what goes back, what stays as it is and why, and nothing changes before you confirm.
- An undo never overwrites or deletes what you did after the job: a file that changed, a place that is taken or an item that fdash cannot recognise stays, and the preview or the result tells you. An undo can be stopped, resumed and undone itself. A folder goes back with what is in it, and stays when something in it is newer than the job. A file that you moved there and that kept its old time can go unnoticed; it then goes back with the folder.
- Deleted and replaced files, copies, changes inside files and files made by a plugin do not go back. Jobs that fdash 0.11 ran can be undone too; those of 0.10 and older cannot, and Undo then says so. "Clear finished" also clears what an undo needs.
- An interrupted job has Cancel in the list of jobs. It then counts as ended, stays in the list, and what it did can be undone.
- A plugin's tab can move to a window of its own and back, as a viewer can: "Move to a new window" in its header or in the menu of its tab. What you were doing goes along, and previews, questions and the progress of the plugin's jobs show in that window. Closing the window closes the plugin; "Attach back" returns it to its panel.
- Text in the PDF viewer can be selected and copied, with the mouse, by a long press or with "Select all", over several pages too. A screen reader reads the text of the pages.
- "Find" (Ctrl+F) in the PDF viewer searches the whole document, marks the matches on the pages, counts them and goes from one to the next. A document without text, such as a scan, says so.
- For plugin authors: in a window of its own `invokeCommand`, `startTask` and `cancelTask` now work, for viewers too. `openPath` and commands that open a page are still refused.
- For plugin authors: a viewer can ask fdash which file comes before and after the one it shows, in the order of the user's list (`page.neighbours(path)`, plugin API 0.6.2), and hears when that order changes.

### Changed

- A plugin opened in "Available" shows its whole description above its versions. On a phone it was cut to one line.
- Next and Previous in the image viewer follow the list you opened the image from: its order, its hidden files when they are shown, and only what its filter leaves. When you sort or filter the list while an image is open, they follow at once. Before, they always went by name and left hidden files out.
- The setting "A click" in "Layout and input" has plainer names for its two choices: "Moves the cursor" and "Selects". Yours stays as it is.
- A plugin's plan that is open for review in two windows is decided once: the other preview closes with a message, and fdash refuses to start the plan again with other choices.
- Large folders open faster and take less memory, in the browser and on the server: the list comes in parts, and the status line counts what has arrived. Over the network it is compressed, and a folder in which nothing changed is not sent again. The scrollbar reaches the last file also in folders of several hundred thousand files.
- Scrolling fast through a large folder is smoother, on a computer and on a phone.
- The PDF viewer keeps your place in the page when you zoom, instead of going back to the top of the page.

### Fixed

- A move to another disk with checksums switched on no longer loses what you save into a file while fdash reads the copy to check it. The changed file now stays where it is, and the job says so.
- On Windows, replacing a file no longer fails when another program, such as a virus scanner, is in the way for only a moment. fdash tries again for about a second, and never when the file was changed meanwhile.
- On a phone, a setting whose choices are long, or that has no room because your text is larger, shows its control below its name instead of cutting the chosen value.
- "Available" on the plugins page fits a phone and a narrow window: a long name, description or version no longer makes the page scroll sideways or pushes the buttons out of sight. In the list of versions the button says "Install", as its version stands beside it.
- The PDF viewer lets go of pages you have scrolled away from. A long document took more memory with every page seen, several hundred MB after 150 pages.
- Home, End and the other cursor keys show the cursor again when you scrolled away from it, also when it is on the first or last row already and stays there.
- Rename (F2) and the menu of a file opened with the keyboard scroll to the file they are for. After you had scrolled away, the name was edited out of view.
- Files that appear, go or change above what you are looking at no longer move the list or make it jump to the cursor, also when the file under the cursor itself is deleted.
- On a phone, going back from the details of a plugin's screen shows its list at once, also with the phone's own Back, which left the whole screen. A key pressed right after the button is no longer lost.
- Back closes the dialog or menu in front of you also when another tab changed its folder meanwhile, such as when an archive it showed is gone.
- After a reload with a dialog, a menu or a selection open the first Back changes the folder again. It did nothing you could see.
- An address, bookmark or reload that is still loading is no longer cancelled when a dialog or menu closes meanwhile.
- A list no longer jumps back to the cursor when only its height or the size of its rows changes: another window size, a turned phone, other touch sizes, a bar that appears under it.
- The page always loads itself again after fdash restarts for installed, updated or removed plugins. Now and then it did not, and it went on with the old plugins until you reloaded it.
- When fdash restarts and you stay in the page because of a text that was not sent, you can reach the text, copy it and reload later. "Restarting…" covered the page for good.
- On Windows no process of fdash stays behind when fdash ends just as it starts a plugin or a job. Such a process did nothing, but it kept the program's file in use until you ended it or restarted the computer.
- The image viewer shows SVG files of up to 5 MB. It said that they could not be shown, in every browser.
- The image viewer no longer waits without an end for a GIF that is cut off, in Safari and other browsers built on WebKit.
- The text and PDF viewers, and plugin pages that read files, work in Safari, where they said that the file could not be read. A page of another plugin that Safari has opened before works from the plugin's next version on, or after you clear Safari's cache. Behind a proxy that changes the `Host` header, set `FDASH_PUBLIC_URL`. At an IPv6 address in place of a host name they still do not work.
- Loading the page again several times within two minutes no longer ends the process of a plugin whose screen is open. Each time took more of its memory.
- After a plugin's process ended by itself, undo in a text field of its screen no longer brings back the text of the record you edited before.
- When a plugin is switched off while its screen is open, fdash also shows you the texts that the plugin had refused, so you can copy them.

## 0.11.0 - 2026-12-26

### Added

- For plugin authors: a plugin can describe a screen as data instead of shipping a web page, and fdash draws it: tables with editable cells, forms, cards, details beside a list, dialogs. It follows the theme and works on a phone. A preview (`pnpm preview:screens`) and test support come with the SDK. The API is new and may still change.
- Plugins can propose changes inside existing files, such as the tags of songs. The preview tells of each file what the plugin says it changes (before and after), its old and new size, how much is written and which other files bytes come from, and nothing happens until you confirm. fdash writes the new file beside the old one, checks it and only then replaces the old one. A file that changed meanwhile or that another program uses stays as it is, with a warning.
- The preview of a plugin's plan is made for hundreds of files: one line for each changed file, what a folder's files have in common said once, and the details behind an arrow. Counts at the top lead to hard links, files unlike the others and changes that the plugin does not explain; in long plans also to each kind of operation. The up and down arrow keys walk through the list.
- A file with several names (hard links), such as a seeded download, is not ticked in that preview, because the change would separate the names. Tick it to change it anyway.
- The server starts its output with the name fdash in large letters and its version. It goes to the standard error; the log on the standard output stays JSON, one object per line.
- For plugin authors: a viewer can ask fdash for a line of a text file of any size, by its number or by a place in it, and for the places or the number of matches of a text (`page.text(path)`, plugin API 0.6.1).
- The text viewer shows files of any size. It opens a log of several hundred MB at once, at any place, and keeps only the text around that place in memory. The scrollbar stands for the whole file, and Home and End go to its ends.
- The text viewer reads UTF-16 files that start with a byte order mark.
- The text viewer has word wrap, which its button "Wrap" (Alt+Z) switches off and on. It is a setting of the plugin as well, and a phone can have its own.
- The text viewer shows line numbers when you switch them on ("Numbers", Alt+N) and goes to a line ("Line…", Ctrl+G), also in files of several hundred MB.
- The text viewer searches the whole file, whatever its size ("Find", Ctrl+F): next, previous, "3 of 120", match case, and Stop for a search that takes long. The server searches; a search is not in the list of jobs.
- "Follow" (Alt+O) in the text viewer keeps the end of a growing file in view, such as a log. It pauses while you scroll up, and notices when a new file takes the place of the old one.
- "Select all" in a large text file says that it selected only the loaded part, and how much that is.

### Changed

- When a plugin's plan writes over an existing file, the file keeps its permissions, owner and other attributes.
- Settings are one window with categories and a search over everything, keyboard shortcuts and plugins included. The window keeps its size, and on a phone it fills the screen.
- Every change in the settings is saved at once; there is no Save button any more. A change that could not be saved is marked at its category until you try it again or change it.
- The plugins page shows one short row for each plugin, with a switch and the label "Built in" where it applies. Version, source, permissions, settings and "Remove…" are on the plugin's own page.
- Panels, controls, touch sizes, mouse, right button, new tabs by swiping, drop on touch and thumbnails are now settings of yours on the server, no longer of one browser. fdash takes over what you chose in a browser the first time you open it there; where two browsers differ, the first one wins.
- A phone can have values of its own, for every setting, the settings of plugins, shortcuts and the action bar too. The switch "Everywhere | Phone" says which values you see; it starts with Phone on a phone. A changed value is marked, says what the other one is, and one press puts it back.
- Every setting that differs from its default has a button that puts it back.
- The page "File types" lists the viewers you chose with "Always use", so you can choose another one or none.
- The image viewer has one setting "Image size" instead of one for small and one for large screens. If you changed either of them, choose the size again; the old values are not taken over. "Auto" limits the size on a phone only, no longer in a small panel on a computer.
- A plugin's settings changed in one window or on one device now reach its open pages everywhere at once.
- **Going back to fdash 0.10 needs a step by hand:** fdash 0.10 does not start any more once this version has run, because this version upgrades the job database (`fdash.db`) at its first start and, when you change a setting, the settings (`users/<user>/settings.json`). Back up `/config` before you update; to go back, stop fdash and restore that backup.

### Fixed

- On a touch screen, "More actions" opens again when the bar has room for all of fdash's own actions and only actions of plugins are left for the menu.
- Scrolling a folder with tens of thousands of pictures stays smooth while their thumbnails arrive.

## 0.10.0 - 2026-12-25

### Added

- Install plugins inside fdash: "Available" on the plugins page lists the plugins of the fdash plugin repository. Search it, install a plugin or choose another version. Pre-releases show on demand, and a version that does not fit says why.
- "Check for updates" on the plugins page finds newer versions of plugins that came from the repository. fdash asks the repository only when you open "Available" or check for updates, and nothing updates by itself.
- Before an update, fdash marks the permissions that the new version asks for in addition.

### Changed

- "Install plugin…" on the plugins page is now called "Install from file…".
- On the plugins page, plugins with an update come first, then the ones you installed, then the built-in ones.
- Installing a plugin over one of the same id from another source (your own package, or a repository) deletes its settings and stored data, unless you choose to keep them.
- **Going back to fdash 0.9 needs a step by hand:** fdash 0.9 does not start with the list of plugin states (`plugins/state.json`) that this version writes, from the first plugin you install, remove or switch on or off. Stop fdash and restore your backup of `/config`. Without a backup, move that one file away: your plugins and their data stay, and every plugin is switched on again.

### Fixed

- The page of a plugin no longer has a second X in its header. Close the page with the X of its tab or with Alt+W.
- In the dark theme the panel no longer flashes in a lighter grey while a viewer or a plugin's page opens.
- With the theme set to dark on a light system, or the other way round, fdash and a viewer's own window start in the chosen theme and no longer flash in the other one.

## 0.9.0 - 2026-12-25

The first release of fdash, a file manager for your own server that you use from a browser on a computer or a phone.

**No login of its own:** whoever reaches fdash can read, change and delete every file in the folders you give it. Run it
only behind a reverse proxy that asks for a login. The
[README](https://github.com/fdash-app/fdash#security-model-read-this-first) explains it and has a complete example.

**Until 1.0, an update may set stored settings, tabs and jobs aside and start with defaults.** Your own files are not
touched by that. Back up `/config` before you update.

### Added

- Two panels with tabs on a wide screen, worked by keyboard or mouse; one panel at a time on a phone, where you swipe between tabs.
- Copy, move, rename and delete files and folders, create folders, upload from your computer and download files, or whole folders as a ZIP archive.
- Deleted files are gone at once: there is no trash.
- Copies, moves, renames, deletes, uploads and downloads of whole folders run as jobs in the background, each in a process of its own. You can cancel a job, try a failed one again, and resume one after a restart of the server.
- fdash looks for conflicts before a copy or a move starts and asks you what to do with files that already exist.
- Type in a list to filter it by name.
- Viewers for images, text and PDF files, and thumbnails for JPEG, PNG and WebP. On a computer a viewer can move to a window of its own.
- ZIP archives open like folders; pack files into a new archive or unpack one.
- SHA-256 checksums of the selected files.
- Bookmarks, saved sets of tabs, a light and a dark theme, and keyboard shortcuts that you can change.
- The web app can be installed on a computer or a phone, over HTTPS.
- Plugins that you install, update and remove in the app. fdash restarts for that; switching a plugin on or off needs no restart.
- Folders can be offered for reading only.
- Docker images for amd64 and arm64. fdash runs as the user and group you choose, not as root.
