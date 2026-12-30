# ADR-0061: Editors are plugins over a changed file that fdash keeps

- **Status:** Accepted (owner 2026-12-29: begin with the editors and "New", do not wait for answers)
- **Date:** 2026-12-28, corrected and simplified 2026-12-29 against the code after 0.15.0

## Context

The owner wants a text editor and a hex editor as plugins of their own, a menu category "New" with an empty text file as its first plugin command, F4 for
editing, plugins that may change files without a preview when the user allowed it, and new content without a fixed limit. What was typed must never be lost,
large files and phones count, and two user interfaces (the web app and later the native one) share one logic.

What there is after the viewers (ADR-0060) and the edits of files (ADR-0049):

| Part                | Today                                                                                                                                                                                                                 | Missing                                |
| ------------------- | --------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- | -------------------------------------- |
| A plugin's plan     | `Plan::requires_confirmation` (`rust/crates/domain/src/plan.rs`) is true for each plugin plan, each delete and each `editFile`; the web app submits it after Run                                                      | a plan the core submits by itself      |
| Changing a file     | `editFile`: the new file as pieces with checked parts, at most 1,000 of each and 32 MiB of new content in a plan (`file_edit_rules.rs`); it always writes the whole new file beside the old one and renames           | writing in place (step 2 of ADR-0049)  |
| A file that differs | `job-runtime/src/executor/edit_file.rs` leaves it alone with a warning; the step is `skipped`, **the job succeeds**                                                                                                   | a save has to look at its step         |
| New content         | a plugin's plan comes as JSON, so `plans.maxWriteFileKilobytes` is at most 1,024; content goes to the worker as a binary stream; the row of the job (`plan_json`) has it in base64, written again at each `save_job`  | content that stands beside the plan    |
| A text              | `ui.textView` / `text_view` over an opened file or up to 256 KiB of the plugin's own text; one logic in `rust/shared/text-model`, drawn by `apps/web/src/infrastructure/text-logic/text-lines.ts`; read only          | typing                                 |
| Encodings           | `rust/crates/encodings` decodes and guesses                                                                                                                                                                           | writing a text back in its encoding    |
| Opened files        | an object of the SDK (`open_file.rs`, `open-files.ts`) with `read`, `stream`, `on_change`, `close`; the core keeps no handle. Changes are looked for about once a second while the screen is seen                     | nothing                                |
| The screen          | the plugin fills the header (`ui.header`, `ui.menu`), borders move (`ui.splitter`), places are remembered, shortcuts are named in the manifest; a button can carry an act that the page does by itself (`.does(...)`) | an act that saves                      |
| Closing a tab       | nothing is asked; only leaving the page is (`Platform.onLeaving`)                                                                                                                                                     | the question when something is unsaved |
| Viewers             | F3, "Open with", one default for an extension (`packages/web-core/src/plugins/viewers.ts`)                                                                                                                            | the same for editors                   |
| Menu categories     | plugin commands only, a submenu from two visible commands on (`modules/command-categories/group-entries.ts`)                                                                                                          | the core's own commands in a category  |

## Decision

### 1. fdash keeps the changed file, not the plugin

The file on the disk stays as it is until a plan is run. What the user changed is kept by the core as **a copy of the original and numbered steps**: at which byte, what
went, what came. The copy is made with the first step.

- **The copy is what makes "never lost" true.** The original may change or vanish while nobody has it open; steps alone would then stand on nothing. It is small, as the
  first editor opens small texts only (decision 7). For large files, later, only steps are kept, and fdash says what that means when the file is changed by another.
- **Steps are only added.** Undo and redo are steps, too, marked as such, so the same list gives the text and both stacks after a restart.
- **fdash does, for every editor alike:** undo and redo, the mark at the tab, the question at closing, keeping over a restart, a file changed meanwhile, the save.
- **The plugin decides** what is on the screen and what its buttons do. It gets facts (changed, can undo, size, encoding, line of the cursor), never the typed text.

| Where                  | What lives there                                                                                                                                                                                          |
| ---------------------- | --------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| fdash's element (page) | the text, all steps, the cursor. A key waits for nothing                                                                                                                                                  |
| Core                   | the copy and the same steps, in SQLite. They come about once a second and before a save, and with the end of the page. What has not arrived waits in the page, and the browser then asks before it leaves |
| Plugin                 | facts only                                                                                                                                                                                                |

**It survives** the plugin's process, the page, the browser and the server, except for what was typed in the last second or so. A restored tab goes on by itself; elsewhere
fdash asks "Unsaved changes from yesterday 18:20: Continue or Discard". Unsaved changes nobody comes back to are kept for 30 days, configurable, and never go before clients had 10 minutes after a start to come back; a command lists them, as a file that is gone cannot be opened to find them.

**Closing** a tab with unsaved changes asks: Save, Keep for later, Discard. "Keep for later" costs nothing, as they are kept already.

**One place edits.** A changed file belongs to one user and one open view, which holds a claim. A second one shows it read-only with "Edit here", which takes the claim; the first becomes read-only at its next step or event.

### 2. Saving is an ordinary job that the core plans

- **Save is an act of fdash,** as "find next" is: a button `.does(changed.save())`, with a shortcut of the manifest (`Ctrl+S`, which nothing reserves). It works while the
  plugin is away. The plugin makes no plan: it has no bytes to put in.
- The core makes an `editFile` from the copy and the steps: pieces, joined with the bytes between them until they fit the limit of 1,000, and the digest of the whole old file
  (`expected.parts`), not only of what goes: whatever somebody else changed in it, the text was not written for that. The core compares it before it makes the plan, and the job once more. The content is at most the 512 KiB of a kept text, whatever a plan of a plugin may write (`plans.maxWriteFileKilobytes`).
- The plan has the plugin as its origin, so the rule of decision 4 holds: `save().directly()` needs the permission, else it is previewed.
- **A save names the last step it holds.** What is typed while the job runs stays unsaved on top. The save has succeeded when its **step** is `done`. A skipped step (changed, read-only, held by another program) leaves everything unsaved and says why. A file with several hard links is previewed first (decision 4).
- **What was tried is remembered.** The core notes the last step of a save before it submits the job. A job that everybody took for lost may still write the file; a file with that text is saved, not changed by somebody else.
- **An interrupted save is not resumed.** At the start the core looks at the step and at the file, and cancels the job, whether it wrote or not: what it would write later may be an old text by then.
- **The kept text goes only when the disk keeps the file.** The job syncs the file and its folder before its step is `done`; without that record the core does it before it takes a file with the text for saved. If the disk does not confirm it, the text stays.
- **The encoding belongs to a step.** The kept file has the encoding of its original, and a step names another one when the text has it from there on ("Change to UTF-8", and its undo). So an undo after a reload brings back
  the bytes together with the way to read them, and the original can be read too. A save gives the original the encoding of the saved step.
- **What is kept is bytes; the encoding is a note of an editor of text.** It is optional, so an editor of bytes keeps, saves and undoes with the same requests and invents nothing. The core reads nothing with it. The text element always sends it and does not go on with
  a record that has none.
- **An undo or a redo that is not the next one of the kept steps is taken.** After a save the kept list begins at the saved text, while the undo of the open page reaches further back. Such a step
  carries the bytes that come back, so the text is right, and the core has no reason to refuse it; a refusal would lose what the user did from then on. Only the undo after a reload is shorter for it. What the core does
  refuse is a gap in the numbers and another step with a number that is kept, as passing over either would lose something without a word.
- After a save the copy and the steps go. Undo goes on over it in the open page; after a reload it begins at the saved state.
- **Changed meanwhile** (seen by the listener or told by the job): a line over the text offers "Load the new version" and "Keep my text". The second puts the user's text on the
  new version as one step from the first difference to the last; the next save is then an ordinary one, and undo leads to the other's version. Nothing is merged and nothing needs an operation "overwrite". A file that is gone is written again by the save (`writeFile`, never over one that came back).

### 3. New content stands beside the plan (after the first editor)

**Kept content** is a file in the core's data folder with an id, an owner, a size and a digest. A plan names a range of it. It goes when no plan, no job that may run
again and no changed file needs it. Small texts do not need it; a hex editor that inserts, "Save as" of a large file and plugins that write large files do.

- All content takes one way after the plan was accepted. The base64 in the job's row, the 32 MiB for a plan and the share of the 50 MB of pending plans go. The binary streams to the worker stay and are fed from the file.
- **The limit belongs to the plugin.** `permissions.content` in the manifest is a size or `"unlimited"`; without it `plans.maxWriteFileKilobytes` holds. The install names it: "Writes files of any size".
- A full disk of the data folder refuses the save with that reason; nothing typed is lost.
- **Save as** is a `writeFile` whose content is pieces, as in `editFile`: the one addition to the operations.
- Until then the row of a finished save keeps the new pieces for `jobs.retentionDays`, as the row of every edit does today.

### 4. Changes without the preview

- **The manifest asks:** `permissions.changes: "direct"`. Without it, it is `"preview"`, as today.
- **The install names it** as a line of its own, and an update that adds it marks it as new.
- **The user takes it back** with a switch on the plugin's page in the settings. Then every plan is previewed again; the plugin need not know. An update does not give it back; a removal and a new install start afresh. It holds for the instance, as the permissions of an install do. A plugin that comes with fdash has what its manifest says, and the same switch.
- **The plugin chooses for each action:** `submit_plan(plan)` is previewed, `submit_plan(plan).directly()` is not. The same for the plan of a task and for a save.
- **Only the confirmation is left out.** Access, validation, conflicts and their questions, the job, crash recovery and undo hold. The core decides and submits the plan itself, in the call that brought it; a client cannot leave out a preview.
- **A plan with something only the user can decide is previewed:** a file with several hard links, and **a delete**. The brief says each delete is confirmed, whoever asks for it, and a deleted file does not come back.
- **A plan that replaces files unasked is previewed, too:** the conflict policy `overwrite` or `overwriteIfNewer` with any operation but `mkdir` and `editFile`. It loses data as a delete does. The policy decides, not whether something is in the way now, as
  it may come later. `ask` asks, `skip` and `rename` lose nothing, and `editFile` replaces no content that was not read and leaves a file alone that changed since.
- There is no rule for empty or harmless operations.
- The job is listed as any other, a save too. A success shows no card, as the screen or the list shows the result.

### 5. The category "New"

- `new` is a well-known category, translated. The core's commands may name a category as those of plugins do; `folder.create` is the first.
- The existing rule stays: a submenu from two visible commands on. Without the plugin the menu shows "New folder" as today.
- A command may have a short title for its submenu ("Folder", "Text file"); elsewhere it shows its whole one ("New text file").
- On a phone the action bar has "New" in the place of "New folder". It opens the list, or runs the only command there is.
- **New text file** is a command of the text editor's plugin: a form with one field, a direct plan with an empty `writeFile`. Two general parts are new: a form field for the name of a new entry, which checks
  the name as New folder does and refuses one that exists while the form is open, and `shows: path` at a plan, which puts the cursor there after the job. The plan has the conflict policy `skip`, so a file made in between stays.
- fdash says nothing about an extension.

### 6. Edit (F4)

- `contributes.editors` has the shape of `viewers`, and the code that finds the viewer of a file finds the editor too: by type, extension and the user's "Always use", which has a map of its own.
- `entry.edit` (F4, Edit) opens it; "Open with" lists viewers and editors apart. An editor is a described screen in a tab of the kind `viewer`; there is no new kind.
- **In a viewer's tab** the editor takes its place, at the same place of the file. fdash hands it on, so the viewer knows nothing of it. In an editor F3 shows the file's viewer in the same way; unsaved changes stay kept and are not asked about, as the tab stays. The key that opened a tab goes back to the list, as F3 does in a viewer today: F4 in an editor.
- A type `*/*` with the least rank, which stands for every file, comes with the hex editor. F3 on a file no viewer knows goes on asking, and its question may then offer the hex editor, which opens read-only.

### 7. The text editor, first small, then large

**First: texts up to 256 KiB in the browser's own text area.** Larger ones open read-only and say so.

- The keyboard, composed letters, autocorrect, dictation, the handles of a finger and the screen reader are the browser's work. fdash compares the text before and after each input (common beginning, common end) and makes a step of the difference. So no letter is lost, whatever a keyboard does, and nothing waits for a trial on phones.
- Undo is fdash's: `historyUndo` and `historyRedo` are taken from the browser.
- The limit is measured (plan, "Measurements"): the time to open a text area grows with the square of its length.
- It has find, go to line, wrap, undo, redo, save, and says encoding and line ends. It has no line numbers, no marks at every match (the current one is selected), no replace, no colours.

**Then: texts up to 2 MiB and 20,000 lines in an editable region** drawn by `text-lines.ts`, with line numbers and all marks: the same steps, the same core, another element inside.
It is fast enough by the measurements, but how phones type into it is only known by a trial on real ones. If that fails, the text area stays, and nothing is lost but the size on a phone.

**Encoding and line ends stay,** in both. Only what was changed is written, so bytes that no encoding explains stay as they are. New text is encoded in the page, for one-byte encodings by the reversed table of letters that decodes them.
A letter that the encoding lacks is said at once, with "Change to UTF-8". Enter writes the line end that the file uses most; pasted text gets the same.

### 8. The hex editor

- A second element, `bytes`: position, bytes and characters side by side, 16, 8 or 4 in a row by the room there is. It asks for what is seen.
- It opens read-only. "Edit" switches editing on; typing overwrites, and "Insert" is a switch of its own. Changed bytes are marked, from the steps.
- The plugin has find (bytes or text), go to, copy as hex or text, and the value under the cursor as numbers. For these its code and the core's search read the **changed** file, which the text editor does not need.
- With a finger the bytes get keys 0 to F drawn by fdash, as a phone's keyboard has no such page; the characters get the phone's own keyboard.
- Files here are of any size, so it keeps steps without a copy of the original, checks the ranges it touches, and says that a foreign change ends the editing: then only what was typed can be copied.

### 9. The logic is shared crates

`rust/crates/file-changes` has steps, undo, pieces and places in bytes. It stands in `rust/crates/` as `encodings` does, because the core uses it and no crate of the core may depend on `rust/shared/`.
`rust/shared/text-edit` turns letters into bytes: differences, line ends, encoding. The web app loads it as a WebAssembly module of its own with the first edit, so that readers of texts pay nothing. The native app uses both as they are.

### 10. Undo of a job

**The editors do not need step 4 of ADR-0049:** while a file is open, undo goes back over saves. Step 4 stays worth having for a plugin that edits many files directly, such as tags.
**The hex editor needs step 2** (writing in place with a journal): without it one changed byte copies a file of 50 GB. The text editor does not.

## What it means for other decisions

| Decision                    | Change                                                                                                                                                                    |
| --------------------------- | ------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| AGENTS.md and brief, rule 4 | Holds: "optionally previewed"                                                                                                                                             |
| Brief 5.3, 8.1, 8.5, 8.6    | "true for every plugin plan" and "always previewed" become "unless the manifest asks for direct changes, the user has not taken it back and the plugin's action wants it" |
| Brief 8.8, 10, 11.4, 11.7   | The two permissions, kept changes and content, F4, "New"                                                                                                                  |
| ADR-0045                    | Its preview rules hold for plans that are previewed. A direct plan needs no window                                                                                        |
| ADR-0049                    | With kept content `writeFile` takes pieces and the limits of new content move to the plugin. The core may make the checked parts                                          |
| ADR-0055, ADR-0060          | None                                                                                                                                                                      |

## Alternatives considered

- **Steps without a copy, for every size** (this ADR until 2026-12-29). One way for all sizes, but when the original changed the text could be rebuilt only by a page that still had it all: after a restart it was lost. The copy costs 256 KiB.
- **Overwrite and Save as as the answers to a foreign change** (likewise). "Keep my text" gives the same with an ordinary edit, and it can be undone.
- **The plugin makes the plan of a save** (likewise). It needs a handle, two round trips and a running plugin, and each editor would do the same.
- **The editable region at once.** It is what the large editor needs, but the first editor would wait for the trial, and its failure would leave nothing.
- **The text area for all.** 2 MiB take 8 seconds to open on a computer and 45 on a slow phone.
- **The text lives in the plugin.** Each key would take a round trip, or the text would be in two places that can differ. VS Code gives an editor of its own kind its own
  model, and with it undo, saving and backup to write; two plugins would write them twice.
- **The text lives in the browser only.** A restart loses it, or it stays on one device, in a store the browser may empty.
- **Only the core has it, the page sends keys.** Typing waits for the network.
- **CodeMirror as the element.** Proven with phones and composed letters, but it holds the document in JavaScript beside the logic in Rust, and the native app could not use it. It is no longer the way out either: the text area is.
- **A hidden text field that receives the keys.** The browser's selection with a finger and its handles would have to be built again.
- **EditContext.** Made for this, but experimental and not in all widely used browsers.
- **A replace of the whole file at each save.** It cannot tell a foreign change in a place the user did not touch from one they did, and would write anew the bytes no encoding explains.
- **Files instead of SQLite for the steps.** A format, its recovery and its cleaning up would be our own; SQLite does it in a transaction.
- **A rule that small or empty changes need no preview.** Refused by the owner: an exception, and the next plugin would need another.
- **Permission for the plugin as a whole, without a choice per action.** Then a plugin that wants a preview for a large change would lose it.
- **A write call for plugins.** Shorter, but without checks, conflicts, recovery and undo.
- **One editor for text and bytes.** Refused by the owner. What they share is in fdash, so nothing is written twice.
- **`edit: true` at a viewer instead of a list of editors.** A viewer and an editor may come from different plugins and have defaults of their own.

## Consequences

- An editor in a plugin is short: a bar, one element, a save that is an act. A third one gets undo, keeping and the closing question for nothing.
- The first editor is useful for configuration files, notes and scripts, on a phone too, before anything is known of phones and editable regions. A log of 5 MiB is for the viewer until later.
- For a while there are two elements for typing, and the smaller one may stay for phones. They share everything but the drawing.
- fdash keeps contents of the user's files in its data folder: unsaved ones until the save, the discard or 30 days, and the pieces of saves in the rows of jobs until those go. The documents have to say so.
- A plugin with direct changes can change any file the user can, whenever its code runs; what it wants to delete or overwrite unasked is still shown. Until now the user saw each plan; now the install is the only question.

## Sources

[Custom editors of VS Code](https://code.visualstudio.com/api/extension-guides/custom-editors) (who holds the document, undo, backup),
[its text buffer](https://code.visualstudio.com/blogs/2018/03/23/text-buffer-reimplementation) (pieces over an unchanged original),
[CodeMirror](https://codemirror.net/) and [its guide](https://codemirror.net/docs/guide/) (the page's own editing, read back from the document; only the visible part drawn),
[beforeinput](https://developer.mozilla.org/en-US/docs/Web/API/Element/beforeinput_event) (cannot always be cancelled, for example with composed letters),
[EditContext](https://developer.mozilla.org/en-US/docs/Web/API/EditContext_API),
[ImHex](https://github.com/WerWolv/ImHex) (values under the cursor, go to, copy as).
