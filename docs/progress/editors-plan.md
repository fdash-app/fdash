# Editors: plan

The plan we build from, for [ADR-0061](../adr/0061-editors-are-plugins-over-a-changed-file.md) (Accepted, owner 2026-12-29). Written on 2026-12-28, held against the code
of 0.15.0 and corrected on 2026-12-29. Steps 1 to 3 are built.

## Rules

- Each step is merged alone and leaves `dev` working. New parts of an API are additions with a fingerprint and a behaviour case (ADR-0048), in both SDKs or in neither.
- **Gate** marks a step that does not go on before its figures are there.
- The app never knows a plugin by its id. Until step 9 a test plugin stands for the editor.
- Sizes are only relative: S is a part of one layer, M goes through several layers, L is a new mechanism with its own tests. No hours, as nothing of this was tried.
- The numbers are names, given on 2026-12-28; the order is the next section. 11 (borders that move) is gone, as `ui.splitter` does it.

## Order

| Turn | #   | Step                                                                                                                      | Size | Needs          | The user notices                                                                                                        | Smaller model |
| ---- | --- | ------------------------------------------------------------------------------------------------------------------------- | ---- | -------------- | ----------------------------------------------------------------------------------------------------------------------- | ------------- |
| 1    | 1   | **Category "New"** (done)                                                                                                 | S    | nothing        | nothing until step 3, as one command is no submenu                                                                      |               |
| 1    | 2   | **Changes without the preview** (done)                                                                                    | M    | nothing        | a line at the install, a switch                                                                                         |               |
| 2    | 3   | **New text file,** the plugin `text-editor` with only this command (done)                                                 | S    | 1, 2           | New: Folder, Text file; the cursor on what was made, for folders too; the new file does not open by itself, F4 opens it |               |
| 3    | 5   | **Edit (F4)** (done)                                                                                                      | M    | nothing        | F4 and its key in the bar once an editor is there                                                                       | yes           |
| 3    | 7a  | **The crate `file-changes`** (done)                                                                                       | S    | nothing        | nothing                                                                                                                 | yes           |
| 4    | 7b  | **Changed files in the core** and the save (done)                                                                         | L    | 2, 7a          | nothing                                                                                                                 | no            |
| 5    | 8a  | **The editable text,** a text area, web app and both SDKs (done)                                                          | L    | 7b             | nothing                                                                                                                 | no            |
| 6    | 9   | **The text editor** as a plugin in Rust (done). **Gate:** the owner's yes to the look, on a computer and on a phone       | M    | 3, 5, 8a       | F4 edits texts up to 256 KiB                                                                                            | with a review |
| 7    | 9b  | **Replace** (done)                                                                                                        | S    | 9              | replace, replace all                                                                                                    | yes           |
| any  | 6   | **Trial of typing** (done, passed) into an editable region on the owner's phones. **Gate** for 8b alone                   | S    | nothing        | nothing                                                                                                                 | the page, yes |
| 8    | 8b  | **The editable region** (begun, paused): up to 2 MiB and 20,000 lines, line numbers, all marks                            | L    | **6**, 9       | larger texts, line numbers                                                                                              | no            |
| 8    | 4   | **Kept content,** `permissions.content`, pieces in `writeFile`, Save as. **Gate:** memory                                 | L    | nothing        | a line at the install; Save as                                                                                          | no            |
| 9    | 10  | **Writing in place** (step 2 of ADR-0049, with the tests it names)                                                        | L    | nothing        | small changes of large files are saved at once                                                                          | no            |
| 10   | 12  | **The element for bytes,** web app and both SDKs, with the keys 0 to F for a finger; reading and searching a changed file | L    | 4, 7b          | nothing                                                                                                                 | no            |
| 11   | 13  | **The hex editor** as a plugin in Rust, editors for `*/*`. Needs the owner's yes to the look                              | M    | 5, 10, 12      | F4 on any file                                                                                                          | with a review |
| last | 14  | **The native app** draws the elements and passes the shared cases                                                         | M    | 8a, its branch | the same editors there                                                                                                  | no            |

One can stop after 3, after 9 and after 13.

**Why this order.** The owner gets a text editor that is really useful after step 9, and nothing before it waits for a phone in somebody's hand. What moved behind it:

| Later                                             | Why the first editor does not need it                                                                 |
| ------------------------------------------------- | ----------------------------------------------------------------------------------------------------- |
| Kept content (4)                                  | the core makes the plan of a save itself, so 256 KiB never meet the limits of a plugin's message      |
| The editable region (8b)                          | the browser's text area does it up to 256 KiB, and does the hard part, keyboards of phones, by itself |
| The changed file read by plugin code and searched | find looks through the text in the page (`own-text-source.ts`); the plugin gets facts, not text       |
| Save as                                           | "Keep my text" answers a foreign change; a copy of the file can be made in the list                   |

**What waits for the phones:** only 8b, and with it larger texts, line numbers and all marks. 4, 5, 7, 8a, 9, 9b, 10, 12, 13 do not.

## Decided on 2026-12-29

The owner said to begin and not to wait for answers, so the recommendations hold:

1. A direct plan that deletes is still confirmed.
2. Unsaved changes are kept for 30 days, configurable.
3. Each save is a job in the list. To look at again after a week of use.
4. F3 on a file no viewer knows may offer the hex editor in its question; F3 keeps asking.
5. Replace is not in step 9 but the first thing after it (9b).
6. Built-in plugins have what their manifest says, and the same switch.

## What steps 1 to 3 have to leave for the later ones

- **2:** "check this plan and submit it directly, or keep it for the preview" is one function of the application that another use case can call (step 7b does): `take_plan` in `plugins/direct_plans.rs`, with the permission, the switch and the reasons for a preview decided inside it.
  `Plan::requires_confirmation` is also true for an `editFile` of any origin, not only for plans of plugins and deletes: a direct plan has to get past that for edits and not for deletes.
- **2:** a direct plan that replaces files unasked (policy `overwrite` or `overwriteIfNewer`) is previewed like one that deletes. An editor needs neither: its save is an `editFile`, or a `writeFile` never over a file that came back.
- **1:** `MenuSubmenu.items[].titleKey` (`packages/web-core/src/commands/menu-layout.ts`) already gives items of a submenu short titles.
- **3:** with `skip` a file made in between ends the job as succeeded with a skipped step; the cursor then goes to that file.

## Measurements

On 2026-12-29 with throwaway pages in headless Chromium, invented lines like a configuration file, other builds running beside. "Phone" is the same computer with a small window and its processor slowed four times, **not a phone**.
Opening, and the median time from a key to the painted letter, in ms:

| Size                          | 64 KiB   | 256 KiB  | 512 KiB    | 1 MiB        | 2 MiB        |
| ----------------------------- | -------- | -------- | ---------- | ------------ | ------------ |
| Text area with wrap, computer | 58 / 16  | 178 / 19 | 607 / 21   | 2,267 / 23   | 7,982 / 39   |
| Text area with wrap, "phone"  | 186 / 24 | 989 / 41 | 2,937 / 74 | 11,880 / 143 | 45,564 / 297 |
| Editable region, computer     | 34 / 16  | 20 / 17  | 22 / 16    | 27 / 17      | 42 / 12      |
| Editable region, "phone"      | 28 / 13  | 68 / 16  | 124 / 17   | 153 / 15     | 180 / 15     |

- Without wrap a text area is about as slow. Hence 256 KiB.
- The region was a `contenteditable="plaintext-only"` with a `div` for a line, in blocks of 1,000 lines with `content-visibility`.
- Finding the difference after a key took 3 ms (median) for 256 KiB on the "phone".
- A hidden copy of the text with the same width gives the exact place of a character in a text area: 24 ms on the computer, 95 ms on the "phone" for 250 KB. Chromium does not scroll to a selection that a script sets.
- **As built** (step 8a, 2026-12-30, headless Chromium on Windows, the debug build of the core; medians of 5 openings, 15 keys, 5 saves), in ms. "Phone" is the processor slowed four times.

| Size                               | 8 KiB     | 64 KiB    | 256 KiB       |
| ---------------------------------- | --------- | --------- | ------------- |
| F4 to the painted text, first time | 52        | 65        | 206           |
| F4 to the painted text, median     | 56        | 86        | 524           |
| A key                              | 10        | 11        | 10            |
| Ctrl+Shift+S to saved              | 60        | 62        | 59            |
| "Phone": opening first / median    | 160 / 173 | 297 / 422 | 1,167 / 3,059 |
| "Phone": a key / a save            | 18 / 156  | 23 / 186  | 38 / 181      |

- A long text that is opened again soon takes longer each time, until the browser cleans up: Chromium does so with a bare text area on an empty page too (256 KiB: 124, 469, 809, ... ms). Going back to a text that is still open takes 9 to 13 ms.
- The mark of the current place, 256 KiB of 5,000 lines, medians of 25 without it / with it: a key 2.0 / 2.0 ms and with find open 3.0 / 3.0 ms, the next place 9.0 / 11.0 ms; with the processor slowed four times 13 / 12, 14 / 13 and 44 / 44 ms.
- All places marked, 256 KiB with 20,000 of them, to the painted frame, medians of 25 before / after: a key 20 / 22 ms, the next place 16 / 16 ms, scrolling 16 / 16 ms; with the processor slowed four times 81 / 87, 50 / 55 and 17 / 26 ms. The worst is a key in lines of 65,000 letters without wrap: 16 / 31, slowed 53 / 174 ms.
- Replace all, undo, redo and undo again, in ms, before and with `--drawing` (decisions log): 64 KiB of short lines 71, 231, 321, 404 and 65, 70, 63, 64; 256 KiB 545, 2,802, 4,210, 5,670 and 478, 479, 486, 481; 18,000 lines with 20,000 places 1,336, 8,018, 12,510, 1,369 and 1,522, 1,243, 1,235, 1,241. A few very long lines take 20 to 70 in all. With the processor slowed four times 256 KiB takes 3 s and 18,000 lines 8 s for each: the browser's work for so many lines.
- Not measured: Safari, Firefox, a real phone.

## Step 5: Edit (F4)

**What:** editors are found, chosen and opened as viewers are.

- **Contracts:** `contributes.editors` in `plugins/manifest-contributions.ts`, the shape of a viewer with a `screen` (an editor in a page is not offered: it has no changed file). Shortcuts and `reads` as for viewers. In the settings a map
  `defaultEditors` beside `defaultViewers`. Plugin API patch, HTTP minor, both SDKs, `docs/plugins.md`.
- **web-core:** `plugins/viewers.ts` and `viewer-commands.ts` work on a list and a map given to them, viewers or editors; no second copy of the ranking. `entry.edit` with F4, "Edit", in `FUNCTION_KEY_ENTRIES` between F3 and F5, hidden while no
  editor is there; in the action bar after Rename. "Open with" has the two groups. In `tab-kinds/viewer/`: `switchViewer` keeps the place of the file (`fileLeftIn`) also between different screens, where it drops `texts` today; F3 and F4 in `VIEWER_KIND.keys` as decision 6 says.
- **Must not happen:** a new tab kind; a list of editors with rules of its own; `*/*` (step 13); a component that asks whether something is an editor.
- **Tests:** `viewers.test.ts` run for both lists; F4 without an editor does nothing and is not in the bar; list to editor, viewer to editor to viewer at the same line, "Always use" for one does not change the other, a plugin switched off, a window of its own, the phone's bar. e2e with the test plugin on both layouts, registry in `docs/testing.md`.
- **Smaller model:** yes; everything has a pattern beside it.

## Step 6: the trial of typing

It decides **only** about 8b, and can be prepared at any time.

- **Built for it:** one throwaway page under `spikes/`, not in the app: the region of the measurements with invented texts of 64 KiB and 2 MiB, which keeps a second copy of the text by the same comparison of before and after that step 8a uses, shows at once when
  the two differ, and writes a log of the input events that can be copied. The page never opens files of the user.
- **Who:** only the owner has phones. The page and a list to tick go to the owner with the preview of step 9, so that it is one sitting: first the real editor (text area), then the page.
- **The list,** on an Android phone with at least two keyboards, on a computer, and on an iPhone if there is one: letters with diacritics; a word the keyboard finishes or corrects; dictation; emoji; a language with composed letters;
  the cursor and the selection with a finger over the edge of the window; cut, copy and paste, also 1 MiB; the keyboard does not cover the line of the cursor; Enter and Backspace held down.
- **Passed** when the two copies never differ and a key is on the screen within 50 ms.
- **Failed:** 8b is built for computers only, or not at all; the owner decides. A fault of the **text area** found there is a fault of 8a and mended before the release.
- **Result, 2026-12-30** (one Android phone, Chrome 159, 2 MiB of text): the copies never differed in 75 comparisons, but a key was on the screen after 80 ms (median; 95th percentile 1.3 s, with Backspace held down), 51 of 56 later than 50 ms. **Not passed yet.** The input itself took about 2 ms; the browser had no time left to draw.
  Before a second trial the region has to draw only what is around the screen. Also to mend: a lower handle dragged over the edge scrolls only while the keyboard is open, and Shift+ArrowDown into a block that is not drawn yet, in the frame of a scroll, can take the selection far down. Hardly any ordinary typing, correction and dictation was in the log, so the second trial needs them.
- **Second trial, 2026-12-30: passed.** The same phone and 2 MiB of text, with only what is around the screen drawn. The copies never differed. From a key to the drawn letter, median and 95th percentile in ms: typing 15 and 22, Backspace held down 15 and 24, dictation 37 and 55, typing after 1 MiB was pasted 12 and 25; the paste itself took 35.

## Step 7a: the crate `file-changes`

**What:** `rust/crates/file-changes`, bytes only, no I/O, no dependency on another crate of ours. It has:

- `Step { number, at, went: length, came: bytes, kind: Typed | Undo | Redo, group }`, checked against the length before it;
- `Changes`: apply a step, the stacks of undo and redo rebuilt from the list alone, the steps that undo or redo a group, one for each of its steps (they get the bytes that went from the original and earlier steps); one step over all of a group would hold everything between its first and last place;
- the pieces of the result (ranges of the original, new bytes), and joining them to at most N with the bytes between; the ranges of the original that go or are joined over, with their SHA-256, for `expected.parts` (at most N of them, too);
- an undo or a redo that is not the one the list gives (one that reaches back over a save) is a change like any other and empties its own stack;
- a place before to a place after and back; rebasing on a save at step N: the pieces up to N are the new original, the later steps stay.

`tooling/architecture/src/rust-workspace.ts`: a line in `RUST_CRATES`, and `RUST_SHARED` may use it, as `encodings`.

- **Tests:** property tests against a plain `Vec<u8>`: any steps give the same bytes; pieces, joined to any N, give the same bytes; undo of everything gives the original, redo the result; the stacks rebuilt from the list equal those kept while typing; a save at any step and more typing equal typing without the save. 100,000 steps of one byte in under a second.
- **Must not happen:** letters, encodings, a clock, a panic on any input from outside.
- **Smaller model:** yes, with exactly these properties.

## Step 7b: changed files in the core

**What:** the core keeps the copy and the steps, says who edits, and saves.

- **Where:** the core's layers, in files named `changed_files` in each. Not a module of ADR-0056: it needs SQLite, events, the end of a job, the maintenance pass and the submission of plans, and a module gets none of these today. It moves with the domains later.
- **Contracts,** `http/changed-file-routes.ts` (HTTP minor), all checked by `AccessPolicy` and by owner:

| Route                              | Body                                                                                   | Answer                                                                                                                                                                         |
| ---------------------------------- | -------------------------------------------------------------------------------------- | ------------------------------------------------------------------------------------------------------------------------------------------------------------------------------ |
| `GET /changed-files`               |                                                                                        | those of the user: id, path, plugin, since when, last step, who has the claim                                                                                                  |
| `POST /changed-files`              | path, plugin, view, SHA-256 of the original the page has, encoding, steps, `replaces?` | id, claim. The core reads the original once and refuses when it is another (`CONFLICT`, reason `changed`) or over the limit. `replaces` does "Keep my text" in one transaction |
| `GET /changed-files/{id}`          |                                                                                        | version of the original and its encoding, all steps, a save in progress                                                                                                        |
| `GET /changed-files/{id}/original` |                                                                                        | the bytes, as a stream route                                                                                                                                                   |
| `POST /changed-files/{id}/claim`   | view                                                                                   | a new claim; the one before is refused from then on                                                                                                                            |
| `POST /changed-files/{id}/steps`   | claim, steps with their numbers                                                        | the last number. A number that is there already is passed over, a gap is refused                                                                                               |
| `POST /changed-files/{id}/save`    | claim, last step, plugin, `directly`                                                   | a job, a plan to preview, or `saved`                                                                                                                                           |
| `DELETE /changed-files/{id}`       | claim, or none from the list                                                           |                                                                                                                                                                                |

An event `changedFile.changed` (the file without its text, saved up to, why not, how it ended) for the other window and the end of a save, and a client's message `changedFiles.inUse`, which keeps what it shows from expiring. `[changes] keepDays = 30` in `fdash.toml`.

- **Port** `ChangedFileStore` (asynchronous, in-memory fake), adapter `sqlite/changed_files.rs`: tables `changed_files`, `changed_file_originals` (the copy, so that a step does not write it again) and `changed_file_steps`; schema version 15. Creating, replacing and dropping are one transaction each.
- **The save:** use case `save_changed_file.rs` makes the `editFile` (or `writeFile` when the file is gone) with `file-changes` and hands it to the function of step 2 with the plugin as origin. It stores `saving { jobId, upTo }` first. When the job ends, the
  coordinator's end tells the use case: the **step** `done` rebases or drops, anything else clears the mark and sends the reason. At the start of the core, marks are resolved from the stored jobs.
- **Limits:** the original 256 KiB, the text after a step 512 KiB, 4 MiB of steps; over that the page replaces the list by one step. A file that a save made longer may have 512 KiB, or what is typed after the save could not be kept.
- **Secrets on the disk:** nothing in the code sets the mode of `fdash.db` today, only of the JSON state files (0600). Set it for the database and its `-wal` and `-shm`, and try `secure_delete`; if `pnpm bench:core` shows a cost for jobs, leave it off. `docs/architecture/stored-state.md` then says what stays where, the new pieces in `plan_json` for `jobs.retentionDays` included.
- **Tests:** use cases with fakes; conformance: steps, a repeated and a missing number, two claims, foreign change before and during a save, a read-only file, hard links, a file gone, a kill of the server before, during and after the save's job, expiry, a deny-all policy. The bytes in the file are always the old or the new ones, and after every kill the text is either saved or still kept.
- **Gate:** the time from the request to the event of the save for 4 and 256 KiB, on Linux and Windows. The start of a worker was 5 ms and a small move 19 ms (`docs/benchmarks/`); an edit also syncs and reads back. Over 200 ms look first at a worker that is ready, never at a way around the job.
  Measured on 2026-12-30 on Windows (NTFS), the release build over HTTP and WebSocket, 236 saves of a one-letter change for each size in four rounds, other work beside (a quarter of the processors): medians of 27 to 32 ms for 4 KiB and 31 to 34 ms for 256 KiB, nine of ten within 54 ms, the slowest 187 and 222 ms; the answer to the request comes after 9 ms. With more than half of the processors busy the medians were 29 to 77 ms and the slowest 358 ms. No worker that is ready is needed. Linux is still to be measured.
- **Must not happen:** bytes of the text in a log, an event or an error; a save judged by the job's status; a write to the user's file outside a job; an operation "overwrite".
- **Smaller model:** no.

## Step 8a: the editable text

**What:** `ui.textEdit` / `text_edit(&file)`, an element that edits an opened file; read-only it is the text view of today.

**Done.** Where it was built otherwise than planned: the state of a changed text is a folder, `packages/web-core/src/changed-texts/` ([Changed files](../architecture/changed-files.md) "The page"), used by `screens/`; the lines over the text and the question at closing are here already, not in step 9; `toUtf8` is an act beside the others;
the first steps go to the core at once, not after a second; Shift+Tab leaves the text, as Alt+F10 does only where there are two panels; fdash itself disables the buttons of save, undo, redo and "to UTF-8". Not built: a button "View" at a text that is too large, which shows read-only right below.

- **Contracts:** `screens/screen-text.ts`: the element (file, wrap, read-only); its facts for the plugin (changed, can undo, can redo, encoding, line ends, line and column, too large, elsewhere), sent as those of the text view and never with text; acts as data beside those of find: `save` (with `directly`), `undo`, `redo`, `goToLine`. Plugin API patch, both SDKs and their test harness.
- **`rust/shared/text-edit`:** before and after to steps, letters to bytes over the line table of `text-model` (a text area turns CR LF and a lone CR into LF, the bytes keep them), encoding back for each `Charset` of the page, line end by majority, groups of undo (a word, a paste). A wasm module of its own, built as `text-web` with a size limit in `tooling/rust/`, set at the first build an eighth over its size.
- **ui-kit:** a primitive `TextEditArea` around `<textarea>`: value, selection, input, the mirror that says where a character stands. Raw text areas elsewhere are not added.
- **web-core** `screens/changed-text.ts`: the state of one changed file (steps not sent, sent, saving, elsewhere, the original changed), over the port `CoreClient`; no React, no DOM. Sends after a second and at once from 16 KiB on; at the end of the page with a request that outlives it (browsers allow 64 KiB there); without a connection it waits and `Platform.onLeaving` asks.
- **Keys:** `key-press.ts` passes only Escape on from a text field, so F3, F4 and Alt+F10 would not work in the editor. Focus in an editable text becomes a kind of its own, where function keys, Escape and chords with Alt alone reach fdash; Ctrl+C, Ctrl+A and the like stay the browser's, although the list binds them. The screen's own shortcuts keep their way.
  Tab types a tab. So a keyboard can leave by Alt+F10, which has to be said in the element's description for screen readers.
- **Closing:** tabs, "close others", a window of its own and Escape go through one function that asks for unsaved changes (Save, Keep for later, Discard); the mark at the tab is a fact of the tab.
- **Tests:** shared cases (before, after, encoding → steps, bytes) run by the crate and by the page; each encoding with a letter it lacks; mixed line ends; bytes no encoding explains stay; composed letters through the browser's protocol in Chromium; paste of 200 KB; a line with 2 s of delay and one that breaks; undo after a save; two windows; the reload in the middle of a word. The time of a key against the table above, in `test:perf`.
- **Must not happen:** the value set by a script while a letter is composed; a round trip before a letter is seen; the typed text in a message to the plugin; an edit without a step.
- **Smaller model:** no.

## Step 9: the text editor

**Built.** The row for find and the one for a line are shared with the text viewer (`plugins/text-viewer/parts`), "Unsaved changes"
is the feature module `unsaved-changes`, and `goToLine` is called `line`, as in the text viewer. The owner's yes to the
look is still open.

**Measured** (2026-12-30, Chromium on the workstation, debug build of the core, medians; CPU slowed 4 times in brackets):
a small file opened in 230 ms (384 ms) and was saved, Ctrl+S to "Saved", in 111 ms (280 ms); a file of 256 KiB opened in
156 ms (831 ms), a typed letter showed its new column after 21 ms (85 ms), and it was saved in 83 ms (262 ms).

**What:** `plugins/text-editor` (Rust) gets its screen, beside the command of step 3. It is modelled on `plugins/text-viewer`.

- Header: Save, undo, redo, find; in the menu wrap, go to line, encoding ("Change to UTF-8"). Below: line and column, encoding, line ends, "Saved". Shortcuts in the manifest: `save` Ctrl+S, `find` Ctrl+F, `goToLine` Ctrl+G; undo and redo have fixed names.
- `editors` for the text types of the text viewer; `permissions.changes: "direct"` (from step 3).
- The lines over the text come from step 8a.
- A command "Unsaved changes" of fdash, shown while there are some, lists them with Open and Discard.
- The owner sees pictures of both layouts and themes, and tries it on a phone, before it is merged. Documents: `docs/plugins.md`, the changelog, what fdash keeps on the disk.
- **Tests:** harness of the SDK; e2e on both layouts: edit and save, close with each answer, restart of page and server with unsaved changes, foreign change with both answers, a file gone, read-only, 256 KiB and one byte more, the plugin's process killed while typing and saving; `pnpm test:rust-plugins`.
- **Measured:** Ctrl+S to "Saved" in the browser; opening and typing at 256 KiB.
- **Must not happen:** the plugin reads the text to save it; words in the plugin that fdash says already.
- **Smaller model:** the plugin and its tests yes, the lines and the list with a review.

**9b, replace (built):** a second field beside find, opened by a switch in that row or with Ctrl+H. Replace and Replace all are acts of `ui.textEdit` (`replace`, `replaceAll`, with `search.replacement`), and either is one step of the text, so one undo. "Replaced N." stands below the rows. A result above 512 KiB is refused and said. Tests: a replacement that contains what is searched, an encoding that lacks a letter, 20,000 places in one step.

## Step 8b: the editable region

**Paused by the owner on 2026-12-30.** What is done, what is temporary and what comes next stands in [large-edit-handover.md](large-edit-handover.md); the code is on `feat/large-edit`.

After step 6. The element of 8a chooses by size what it draws with; nothing else knows. The region is `text-lines.ts` made editable: while a letter is composed the line is not touched, afterwards the lines that changed are read back and compared as in 8a, and drawn from the state. Selection over the edge of what is drawn is that of the viewer.
The limits of 7b rise to 2 MiB for the original. Tests: all cases of 8a again on the region, and the log of the trial played back. Texts over 2 MiB stay read-only; they are a step of their own, with steps without a copy (ADR-0061, decision 1).
If the region proves itself on phones for a while, the text area goes, so that one element is left.

## Step 4: kept content

**What:** new content is a file in the core's data folder that a plan names.

- **Contracts:** the content of a `writeFile` and the new pieces of an `editFile` are `{ content: id, from, length }` beside today's inline form, which the core turns into the former when it takes a plan; `writeFile` takes pieces; `permissions.content` (a size or `"unlimited"`), shown at the install as `changes` is; a task writes content as a stream through the SDK (`content.write()`); an upload route for the page; the worker's protocol raised.
- **Port** `ContentStore`: write as a stream with a digest, open a range, name who needs it, sweep. Adapter: files under `<data>/content/`, mode 0600, written under a partial name, synced before the plan is accepted; the references in SQLite. Sweep at the start and in the maintenance pass.
- **The row of a job** keeps size and digest instead of base64 and is written with the plan once; progress and state are saved without it. Undo of a `writeFile` takes the digest from there (`steps_back.rs` makes it from the content today). Content goes with the last job that may need it: a succeeded one needs none, a failed one until its retry is impossible.
- **Files touched:** `domain` plan and `file_edit_rules.rs`, `sqlite/plan_codec.rs`, `file_edit_codec.rs`, `job_row.rs`, `memory_plan_store.rs`, `job-runtime` writeFile and `edit_file.rs`, `rust/modules/undo`, both SDKs. ADR-0049 gets an amendment.
- **Save as** in the text editor: a name, then a `writeFile` made by the core.
- **Tests:** a kill at each point between the first byte and the end of the job; a full disk; a retry; two plans with one content; the sweep never takes one in use; a plan of 0.15 is still read or set aside as the rules for stored data say.
- **Gate:** resident memory of core and worker while 1 GiB of new content is saved, against 1 MiB: no growth with the size. `pnpm bench:core` before and after.
- **Must not happen:** the worker learns a path outside the roots; content in a log; a plugin that names content of another plugin or user.
- **Smaller model:** no.

## Steps 10, 12, 13, 14

To be written out when their turn comes, against the code of that day. **10** is step 2 of ADR-0049 and its tests: a disk that loses writes, a kill at each call. **12** needs the `read`, `stream` and search over a changed file, steps without a copy, places over 4 GiB.
**13** needs `*/*` in `MimeTypeSchema`, which refuses it today, and is tried on a sparse file of 50 GB. **14** draws the same elements over the same crates; its branch has to catch up first ([HANDOFF.md](HANDOFF.md#the-native-app)).

## Risks

| Risk                                                                                  | How it is held                                                                                                                              |
| ------------------------------------------------------------------------------------- | ------------------------------------------------------------------------------------------------------------------------------------------- |
| **Losing what was typed.** The worst fault of an editor                               | numbered steps and a copy in the core, tests that kill each part; the most that can go is about a second                                    |
| **A text area behaves otherwise in Safari and Firefox,** or is slower on a real phone | comparing before and after needs no event to be right; the owner tries it before step 9 is merged; the limit is one number                  |
| **The region fails on phones**                                                        | the text area stays; only 8b is lost                                                                                                        |
| **256 KiB is too small** for what the owner edits                                     | the line says so and offers the viewer; 8b comes next. Up to 512 KiB would open in about 3 s on a slow phone                                |
| **A save feels slow,** as it starts a process                                         | the gate of 7b                                                                                                                              |
| **A plugin with direct changes does harm,** also by overwriting                       | the line at the install, the switch, checks, recovery. It is trust in a plugin, and the text at the install has to say so                   |
| **Contents of files in the data folder** (passwords in a `.env`)                      | mode 0600, gone with the save or the discard, 30 days, a sentence in the documents. The pieces of a save stay in the job's row until step 4 |
| **Many saves fill the list of jobs**                                                  | no card after a success; to look at after a week of use                                                                                     |
| **The second wasm module is large**                                                   | it is loaded with the first edit only, and has a limit from the first build                                                                 |
| **Writing in place** destroys old bytes before the new ones are complete              | the journal and the tests of ADR-0049; only the hex editor waits for it                                                                     |

## Later, each on its own

Texts over 2 MiB, colours for languages, several cursors, a change of the encoding or of all line ends beyond "Change to UTF-8" (a plan as "converting a file"), undo of a finished job for changes inside files (step 4 of ADR-0049).
Templates for binary formats, comparing files and checksums are not planned for the hex editor.
