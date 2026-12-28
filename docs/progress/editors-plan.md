# Editors: plan

Plan of 2026-12-28 for [ADR-0061](../adr/0061-editors-are-plugins-over-a-changed-file.md) (Proposed). It starts after the
[viewers](viewers-as-plugins-plan.md); steps 1 to 5 need little or nothing of them and may come earlier. Nothing is built.

> **To be corrected before anyone builds it.** Written on 2026-12-28, before most of the [viewers' plan](viewers-as-plugins-plan.md) was built, and not compared with the result since.
>
> - Step 11 is overtaken by `ui.splitter()`, and "before step 12 of the viewers" with it.
> - What the steps need of the viewers, and the sizes named under "Risks", have to be looked up again.
> - [ADR-0061](../adr/0061-editors-are-plugins-over-a-changed-file.md) says what to correct there. Nothing starts before the owner's yes.

## Rules

- Each step is merged alone and leaves `dev` working. New parts of an API are additions with a fingerprint and a behaviour case (ADR-0048), in both SDKs or in neither.
- **Gate** marks a step that does not go on before its figures are there.
- The app never knows a plugin by its id.
- Sizes are only relative: S is a part of one layer, M goes through several layers, L is a new mechanism with its own tests, as step 7 of the viewers. No hours, as nothing of this was tried.

## Steps

| #   | Step                                                                                                                                                                                                                  | Size | Needs                    | The user notices                                                     | Tests                                                                                         |
| --- | --------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- | ---- | ------------------------ | -------------------------------------------------------------------- | --------------------------------------------------------------------------------------------- |
| 1   | **Category "New".** The core's commands may have a category and a short title; "New" in the phone's action bar                                                                                                        | S    | nothing                  | nothing until step 3, as one command is no submenu                   | web-core, menus, phone                                                                        |
| 2   | **Changes without the preview.** `permissions.changes`, the switch in the settings, `directly()` for commands, tasks and screens; the core submits                                                                    | M    | nothing                  | a line at the install, a switch                                      | use cases (asked, not asked, taken back, not allowed), hard links, conformance                |
| 3   | **New text file.** The plugin `text-editor` with only this command, the form field for a new name, `shows`                                                                                                            | S    | 1, 2                     | New: Folder, Text file; the cursor on what was made, for folders too | names (taken, not allowed, without an extension), a file made in between, e2e on both layouts |
| 4   | **Kept content.** The store, plans that name it, streams to the worker, pieces in `writeFile`, `permissions.content`; the row of a job keeps its plan once. **Gate:** memory of core and worker does not grow with it | L    | nothing                  | a line at the install                                                | a kill at each point, full disk, retry of a job, cleaning up, 1 GiB of new content            |
| 5   | **Edit (F4).** `editors`, defaults, "Open with" in two groups, the place handed on. A test plugin stands for the editor                                                                                               | M    | viewers 8                | F4 and its key in the bar once an editor is there                    | matching, a tab from viewer to editor and back, phone                                         |
| 6   | **Trial of typing.** Throwaway: an editable region over `text-lines.ts`, on real phones. **Gate:** see below                                                                                                          | M    | viewers 7                | nothing                                                              | a list of what was tried with which keyboard                                                  |
| 7   | **Changed files.** The shared crate, the store of steps, one view that edits, the mark, the closing question, a file changed meanwhile                                                                                | L    | 4; viewers 5             | nothing                                                              | property: steps and pieces give the same bytes; kill of page, plugin and server; two windows  |
| 8   | **The editable text,** web app and both SDKs                                                                                                                                                                          | L    | 6, 7; viewers 7, 11      | nothing                                                              | shared cases, composed letters, paste, each encoding, a network with a delay of 2 s           |
| 9   | **The text editor as a plugin in Rust.** Needs the owner's yes to the look                                                                                                                                            | M    | 3, 5, 8; viewers 9, 10   | F4 edits texts                                                       | e2e: edit, save, restart with unsaved changes, foreign change, phone                          |
| 10  | **Writing in place** (step 2 of ADR-0049, with the tests it names)                                                                                                                                                    | L    | nothing                  | small changes of large files are saved at once                       | those of ADR-0049: a disk that loses writes, a kill at each call                              |
| 11  | **Borders the user moves** (`resizable()`), before step 12 of the viewers                                                                                                                                             | S    | viewers 2                | nothing                                                              | shared cases, keys, a double click                                                            |
| 12  | **The element for bytes,** web app and both SDKs, with the keys 0 to F for a finger                                                                                                                                   | L    | 7                        | nothing                                                              | shared cases, places over 4 GiB, 16, 8 and 4 in a row, phone                                  |
| 13  | **The hex editor as a plugin in Rust.** Needs the owner's yes to the look                                                                                                                                             | M    | 5, 10, 11, 12; viewers 9 | F4 on any file                                                       | e2e: overwrite, insert, undo, find, a file of 50 GB (sparse)                                  |
| 14  | **The native app** draws both elements and passes the shared cases                                                                                                                                                    | M    | 8, 12, its own branch    | the same editors there                                               | shared cases                                                                                  |

**Order:** 1, 2, 3 give the owner the empty text file early. Then 6, as its result decides about 8, with 4, 5 and 10 beside it. Then 7, 8, 9, and 11, 12, 13.
One can stop after 3, after 9 and after 13.

## What has to be shown at the gates

**Step 4.** Resident memory of the core and the worker while 1 GiB of new content is saved, against 1 MiB.

**Step 6,** on a real Android phone with at least two keyboards, on a desktop in Chromium, and on an iPhone if there is one:

- letters with diacritics, a word the keyboard finishes or corrects, dictation, emoji, a language with composed letters
- the cursor and the selection with a finger, over the edge of what is loaded; cut, copy and paste, also a paste of 1 MiB
- the open keyboard does not cover the line of the cursor
- a key is on the screen in the next frame on the desktop, and within 50 ms on the phone, whatever the network does

If letters get lost or doubled and it cannot be mended, the element is made with CodeMirror for files that fit in memory, and larger ones stay read-only in the web app. That is a decision for the owner, as the text then has two implementations.

**Step 9.** Ctrl+S to "Saved" for a small file, on a real server and a real phone. A save starts a process of its own; what that costs in an editor was not measured. If it is felt, first
look at a worker that is ready before the key, not at a way around the job.

## Risks

| Risk                                                                                  | How it is held                                                                                                            |
| ------------------------------------------------------------------------------------- | ------------------------------------------------------------------------------------------------------------------------- |
| **Typing on phones.** Keyboards behave differently, and headless tests do not show it | the trial before the element is built (6), the way out above                                                              |
| **Losing what was typed.** The worst fault of an editor                               | steps are numbered and kept in the core; the tests kill each part; the most that can go is about a second                 |
| **Writing in place** destroys old bytes before the new ones are complete              | the journal and the tests of ADR-0049; without step 10 the hex editor waits, the text editor does not                     |
| **A plugin with direct changes does harm**                                            | the line at the install, the switch, checks, recovery. It is trust in a plugin, and the text at the install has to say so |
| **Contents of files in the data folder** (passwords in a `.env`)                      | mode 0600, gone with the save or the discard, a time limit, a sentence in the documents                                   |
| **Many saves fill the list of jobs and the history**                                  | no card after a success; if it disturbs, see the open question 3                                                          |
| **The web module for texts grows** (112 of 125 KB)                                    | the crate of steps is loaded with the first edit, as a module of its own; encoding of new text is in the core             |
| **An edit of a very large range** (delete 10 GB) has to be read for its digest        | the core reads it in the background as a search does; the save waits for it and says so                                   |
| **Screen readers.** An editable text of which only a part is loaded                   | a small file is loaded whole; for a large one the limit is said, as in the viewer                                         |

## Open for the owner

| #   | Question                                                                                                                                                                                                                                  | Recommendation                                                                                                       |
| --- | ----------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- | -------------------------------------------------------------------------------------------------------------------- |
| 1   | **May a direct plan delete?** The brief (5.3, 7.5) says each delete is confirmed, whoever asks for it. A deleted file does not come back. (A) the rule for deleting stays, also here. (B) the permission leaves out this confirmation too | A. It is no new exception but the rule that holds today, and neither editor deletes. With a trash one day B is right |
| 2   | **How long are unsaved changes kept** when nobody comes back to them?                                                                                                                                                                     | 30 days, as finished jobs, named in the settings of the instance                                                     |
| 3   | **Each save is a job in the list.** Is it all right to see "Save notes.txt" several times?                                                                                                                                                | Yes at first: it changed a file, and that is what the list is for. To look at again after a week of use              |
| 4   | **F3 on a file no viewer knows** asks today how to open it. May the hex editor be offered there, as it opens read-only?                                                                                                                   | Yes, in the question only; F3 keeps asking                                                                           |
| 5   | **Is replace part of the first text editor?** The task names find only                                                                                                                                                                    | Not in step 9. It is the first thing after it, small once the changed file is there                                  |
| 6   | **Do built-in plugins ask for direct changes?** They have no install                                                                                                                                                                      | They have what their manifest says, and the same switch in the settings                                              |

What follows from the task and is decided in the ADR without a question: one place edits at a time, nothing is merged with a foreign change, saving keeps encoding and line ends, a file with several hard links is previewed.

## Later, each on its own

Replace, colours for languages, several cursors, a change of the encoding or of all line ends (a plan as "converting a file"), undo of a finished job for changes inside files (step 4 of ADR-0049).
Templates for binary formats, comparing files and checksums are not planned for the hex editor.
