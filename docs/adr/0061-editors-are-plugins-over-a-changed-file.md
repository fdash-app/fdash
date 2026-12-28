# ADR-0061: Editors are plugins over a changed file that fdash keeps

- **Status:** Proposed
- **Date:** 2026-12-28

> **To be corrected before anyone builds it.** Written on 2026-12-28, before most of the [viewers' plan](../progress/viewers-as-plugins-plan.md) was built, and not compared with the result since.
>
> - Decision 9 (`resizable()`), and its line under "What it means for other decisions", are overtaken: `ui.splitter()` is there, and a screen can remember its place.
> - `split` is gone with plugin API 0.7.0, encodings are built (`rust/crates/encodings`), and a plugin fills the header of its tab itself. What the ADR says of these, of opened files and of texts as an element (`ui.textView`, `text_view`) has to be held against that.
> - The trial of typing on real phones (step 6 of the [plan](../progress/editors-plan.md)) comes before the text editor: its result decides about the element.
> - The questions under "Open for the owner" in the plan are not answered.

## Context

The owner wants a text editor and a hex editor as plugins of their own, a menu category "New" with an empty text file as its first plugin command, F4 for
editing, plugins that may change files without a preview when the user allowed it, and new content without a fixed limit. It is built after the
[viewers](../progress/viewers-as-plugins-plan.md) (ADR-0060) and changes no part of them.

What there is, and what stands in the way:

| Part                | Today                                                                                                                                     | Missing                                   |
| ------------------- | ----------------------------------------------------------------------------------------------------------------------------------------- | ----------------------------------------- |
| A plugin's plan     | always waits for the preview; the web app submits it after Run                                                                            | a plan the core submits by itself         |
| New content         | inside the plan: base64 in the plugin's message (64 MiB with all else), in the memory of the server and the worker, in the row of the job | content that stands beside the plan       |
| Its limits          | 1 MiB for an operation (`plans.maxWriteFileKilobytes`), 32 MiB for the edits of a plan, 50 MB for all pending plans                       | a limit of the plugin                     |
| The row of a job    | `save_job` writes `plan_json` again each time the job is saved                                                                            | a plan that is written once               |
| Changing a file     | `editFile`: the new file as pieces (ADR-0049), at most 1,000, always by copying the whole file                                            | writing in place (step 2 of ADR-0049)     |
| A text              | read only; its places are bytes of the original file, and its logic is one crate (`text-model`)                                           | typing                                    |
| A screen's messages | 512 KiB for one step, 15 to 60 ms for a round trip                                                                                        | a place for typed text that needs neither |
| Menu categories     | plugin commands only (`group-entries.ts`), a submenu from two visible commands on                                                         | the core's own commands in a category     |
| Viewers             | F3, "Open with", one default for an extension                                                                                             | the same for editors                      |

## Decision

### 1. A changed file is one thing, and fdash keeps it

An opened file (ADR-0060) can be **changed**. The plugin gets a handle; the file on the disk stays as it is until a plan is run.

- **The changes are steps:** at which place, what went, what came. The original is never copied. From the steps comes a list of pieces: ranges of
  the original and new content, which is what `editFile` takes. Memory grows with the changes, not with the file.
- **A changed file is an opened file too:** `read` and `stream` give the new content. So searching, counting lines and a plugin's own reader work on
  what the user sees, by the code that reads an ordinary file.
- **The logic is one crate in `rust/shared/`,** used by the web app (WebAssembly), the native app and the core: steps, pieces, undo and redo, places before and after.
- **fdash does, for every editor alike:** undo and redo, the mark for unsaved changes at the tab, the question at closing, keeping the
  changes over a restart, a file changed meanwhile, Ctrl+S as a shortcut that calls the plugin's save.
- **The plugin decides** what is on the screen, what its buttons do and what saving means: it makes the plan from the handle.

| Where                  | What lives there                                                                                                                          |
| ---------------------- | ----------------------------------------------------------------------------------------------------------------------------------------- |
| fdash's element (page) | what is seen of the original, all steps, the cursor. A key is drawn from here and waits for nothing                                       |
| Core                   | the same steps, in a file of its data folder. They come about once a second and before a save, a search and the end of the page, numbered |
| Plugin                 | the handle: changed or not, can undo, size, encoding, the cursor's place. No typed text, unless its code reads the changed file           |

**It survives** the plugin's process, the page, the browser and the server, except for what was typed in the last second or so. The next time the file is opened, on whatever
device, the changes are there: the tab goes on by itself, elsewhere fdash asks "Unsaved changes from yesterday 18:20: Continue or Discard".

**One place edits.** A changed file belongs to one user and one open view. A second tab, window or device shows it read-only with "Edit here", which takes it over.

### 2. Saving is a plan with pieces

- The core makes the pieces from the steps. It joins the nearest ones, with the bytes between them as new content, until they fit the limit of 1,000, so an edit in 20,000 places can be saved.
- **Checked parts** (ADR-0049) are made by the core: when a step first touches a range of the original, the core reads that range and keeps its digest. A foreign
  change there is noticed even with equal size and time.
- After the job the changed file stands on the new version. Undo goes on over the save, as each step holds what it took away, up to 1 MiB; a larger one ends the
  undo there, and fdash says so before it.
- What is typed while the job runs stays unsaved on top of the new version.
- **Save as** is a `writeFile` whose content is pieces, as in `editFile`. This is the one addition to the operations.
- **Changed meanwhile** (seen by the listener of ADR-0060, or by the job, which then writes nothing): a line over the text offers Load again, Overwrite and Save as.
  Nothing is merged. The steps stand on the old version, which is gone from the disk by then. So Overwrite and Save as need all of it in the page, which holds for
  files up to 2 MiB and 20,000 lines (they are loaded whole). For a larger one only Load again is left, and the new texts can be copied first.

### 3. New content stands beside the plan

**Kept content** is a file in the core's data folder with an id, an owner, a size and a digest. A plan names a range of it. It goes when no plan, no job that may run
again and no changed file needs it.

- **Who writes it:** the page (a changed file), a task of a plugin as a stream, and the core itself for content that comes inside a plan as today. So all content takes one way after the plan was accepted.
- **What goes:** base64 in the job's row, the 32 MiB for a plan, the content in the memory of the server and the worker, and a share in the 50 MB of pending plans. The binary
  streams to the worker (`writeFile`) stay and are fed from the file; the worker writes as it reads. The worker still knows no path outside the roots.
- **The limit belongs to the plugin.** `permissions.content` in the manifest is a size or `"unlimited"`. Without it `plans.maxWriteFileKilobytes` (1 MiB) holds. The install names it: "Writes files of any size".
- A full disk of the data folder refuses the save with that reason; nothing typed is lost.

### 4. Changes without the preview

- **The manifest asks:** `permissions.changes: "direct"`. Without it, it is `"preview"`, as today.
- **The install names it** as a line of its own, and an update that adds it marks it as new.
- **The user takes it back** with a switch on the plugin's page in the settings. Then every plan is previewed again; the plugin need not know. An update does not give it back.
- **The plugin chooses for each action:** `submit_plan(plan)` is previewed, `submit_plan(plan).directly()` is not. The same for the plan of a task.
- **Only the confirmation is left out.** Access, validation, conflicts and their questions, the job, crash recovery and undo hold. The core decides and submits the plan itself, in the call that brought it; a client cannot
  leave out a preview.
- **A plan with a choice that only the preview offers is previewed.** Today that is one: a file with several hard links.
- There is no rule for empty or harmless operations. A plan that deletes is an open question ([plan](../progress/editors-plan.md) "Open for the owner").
- The job is listed as any other. A success shows no card, as the screen or the list shows the result.

### 5. The category "New"

- `new` is a well-known category, translated. The core's commands may name a category as those of plugins do; `folder.create` is the first.
- The existing rule stays: a submenu from two visible commands on. Without the plugin the menu shows "New folder" as today.
- A command may have a short title for its submenu ("Folder", "Text file"); elsewhere it shows its whole one ("New text file").
- On a phone the action bar has "New" in the place of "New folder". It opens the list, or runs the only command there is.
- **New text file** is a command of the text editor's plugin: a form with one field, a direct plan with an empty `writeFile`. Two general parts are new: a form field for the name of a new entry, which checks
  the name as New folder does and refuses one that exists while the form is open, and `shows: path` at a plan, which puts the cursor there after the job. The plan has the conflict policy `skip`, so a file made in between stays.
- fdash says nothing about an extension.

### 6. Edit (F4)

- `contributes.editors` has the shape of `viewers`, and the code that finds the viewer of a file finds the editor too: by type, extension and the user's "Always use".
- `entry.edit` (F4, Edit) opens it; "Open with" lists viewers and editors apart. A type `*/*`, with the least rank, stands for every file.
- **In a viewer's tab** the editor takes its place, at the same byte of the file. fdash hands on the place, so the viewer knows nothing of it. F3 goes back the same way, after the question when something is unsaved.

### 7. The text editor

- **Typing is in fdash's element,** over the reader and the view of ADR-0060. The element is an editable region of the page: the browser gives the cursor, the selection with a finger, autocorrect and composed
  letters; the element turns what happened into steps and draws from its own state. While a letter is composed it does not touch that line.
- **Encoding and line ends stay.** Only pieces change, so bytes that no encoding explains stay as they are. The core encodes new text with the crate of ADR-0060. A letter that the encoding lacks is said at once, with
  "Change to UTF-8". Enter writes the line end that the file uses most; pasted text gets the same.
- The plugin has the bar, find, go to line, wrap and numbers, and says what it saves. What it does not have at first: replace, colours, several cursors.

### 8. The hex editor

- A second element, `bytes`: position, bytes and characters side by side, 16, 8 or 4 in a row by the room there is. It asks for what is seen.
- It opens read-only. "Edit" switches editing on; typing overwrites, and "Insert" is a switch of its own. Changed bytes are marked, from the steps.
- The plugin has find (bytes or text), go to, copy as hex or text, and the value under the cursor as numbers, which it reads through the handle.
- With a finger the bytes get keys 0 to F drawn by fdash, as a phone's keyboard has no such page; the characters get the phone's own keyboard.

### 9. Borders the user moves

`row` and `column` of ADR-0060 get `resizable()` at a part. fdash draws the border and keeps the size for each device and screen by the part's name, as it does for `split` today; a double click puts it back. Without it a size is fixed.

### 10. Undo of a job

**The editors do not need step 4 of ADR-0049.** While a file is open, undo goes back over saves by the steps. Step 4 stays worth having on its own, for a plugin that edits many files directly,
such as tags; it can take its old bytes into kept content.

**The hex editor needs step 2** (writing in place with a journal): without it one changed byte copies a file of 50 GB.

## What it means for other decisions

| Decision                    | Change                                                                                                                                                     |
| --------------------------- | ---------------------------------------------------------------------------------------------------------------------------------------------------------- |
| AGENTS.md and brief, rule 4 | Holds: "optionally previewed"                                                                                                                              |
| Brief 5.3, 8.1, 8.5, 8.6    | "true for every plugin plan" and "always previewed" become "unless the manifest asks for direct changes, the user agreed and the plugin's action wants it" |
| Brief 8.8, 10, 11.4, 11.7   | The two permissions, kept content and changes, F4, "New"                                                                                                   |
| ADR-0045                    | Its preview rules hold for plans that are previewed. A direct plan needs no window                                                                         |
| ADR-0049                    | `writeFile` takes pieces; the limits of new content move to the plugin; the core may make the checked parts                                                |
| ADR-0055                    | None                                                                                                                                                       |
| ADR-0060                    | `resizable()` is added before `split` goes, else borders that move today would stop                                                                        |

## Alternatives considered

- **The text lives in the plugin.** Each key would take a round trip, or the text would be in two places that can differ. VS Code gives an editor of its own kind its own
  model, and with it undo, saving and backup to write; two plugins would write them twice.
- **The text lives in the browser only.** Simple, but a restart loses it, a search over a large file is not possible, and saving would send it through the plugin's messages.
- **Only the core has it, the page sends keys.** Typing waits for the network.
- **The whole text in memory.** Simple for small files. For large ones a second way would be needed, and saving would rewrite everything, the bytes no encoding explains included.
- **CodeMirror as the element.** It is proven with phones and composed letters. But it holds the whole document in the page, in JavaScript, beside the logic in Rust, and the native
  app could not use it: two implementations of one thing. It stays the way out if the trial of typing fails (plan, step 6).
- **A hidden text field that receives the keys.** The browser's selection with a finger and its handles would have to be built again.
- **EditContext.** Made for this, but experimental and not in all widely used browsers.
- **A replace of the whole file at each save.** Works today up to 1 MiB. It cannot tell a foreign change in a place the user did not touch from one they did, and a large file goes over the network for one letter.
- **A rule that small or empty changes need no preview.** Refused by the owner: an exception, and the next plugin would need another.
- **Permission for the plugin as a whole, without a choice per action.** Then a plugin that wants a preview for a large change would lose it.
- **A write call for plugins.** Shorter, but without checks, conflicts, recovery and undo.
- **A higher limit in the present way.** Content in base64 three times in memory and in every save of the job's row.
- **One editor for text and bytes.** Refused by the owner. What they share is in fdash, so nothing is written twice.
- **`edit: true` at a viewer instead of a list of editors.** A viewer and an editor may come from different plugins and have defaults of their own.

## Consequences

- An editor in a plugin is short: a bar, one element, a save. A third one (pictures' notes, a table) gets undo, drafts and the closing question for nothing.
- fdash keeps contents of the user's files in its data folder while something is unsaved. The files have the mode 0600 and go with the save or the discard; the documents have to say so.
- A plugin with direct changes can change and overwrite any file the user can, whenever its code runs. Until now the user saw each plan; now the install is the only question.
- Typing in the web app is the riskiest part: keyboards of phones differ and tests in a headless browser do not show it.
- Two user interfaces have to draw an editable text and bytes. The native app needs no logic of its own for them.
- New state in the core: kept changes and kept content, with cleaning up after crashes.

## Sources

[Custom editors of VS Code](https://code.visualstudio.com/api/extension-guides/custom-editors) (who holds the document, undo, backup),
[its text buffer](https://code.visualstudio.com/blogs/2018/03/23/text-buffer-reimplementation) (pieces over an unchanged original),
[CodeMirror](https://codemirror.net/) and [its guide](https://codemirror.net/docs/guide/) (the page's own editing, read back from the document; only the visible part drawn),
[beforeinput](https://developer.mozilla.org/en-US/docs/Web/API/Element/beforeinput_event) (cannot always be cancelled, for example with composed letters),
[EditContext](https://developer.mozilla.org/en-US/docs/Web/API/EditContext_API),
[ImHex](https://github.com/WerWolv/ImHex) (values under the cursor, go to, copy as).
