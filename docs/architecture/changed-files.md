# Changed files

Part of the [architecture overview](../architecture.md). The reasons are in [ADR-0061](../adr/0061-editors-are-plugins-over-a-changed-file.md), decisions 1 and 2.

An editor changes a text in the page, and the core keeps the bytes of the file as it was opened and every step since. So nothing that was typed is lost with the page, the
plugin, the browser or the server. The user's file changes only by the job of a save. The two faults that count here are a text that is lost and somebody else's change that is written over.

| Part                                                        | What                                                                                                                      |
| ----------------------------------------------------------- | ------------------------------------------------------------------------------------------------------------------------- |
| contracts `http/changed-files.ts`, `changed-file-routes.ts` | the routes below `/changed-files`, the event `changedFile.changed`, the client's message `changedFiles.inUse`, the limits |
| `fdash-file-changes`                                        | steps to a text and to the pieces of an edit, pure ([Packages](packages.md))                                              |
| `fdash-application` `changed_files/`                        | `ChangedFiles`: one lock for each file, what became of a save, what open clients show                                     |
| `fdash-application` `use_cases/`                            | `changed_files` (list, read, claim, discard), `keep_changed_file`, `add_changed_steps`, `save_changed_file`               |
| port `ChangedFileStore`                                     | `SqliteChangedFileStore` ([Stored state](stored-state.md)); every method is one transaction                               |

**Keeping.** `POST /changed-files` brings the first steps and the SHA-256 of the file as the page has it. The core reads the file once and refuses when it is another one. A user has one record of
a path. Steps have numbers without a gap: one that is kept already is passed over when it is the same and refused when it is another, so a page whose connection broke sends its batch again. A batch is taken whole or not at
all, and it is on the disk when the answer comes. The number goes on over saves, and `original.step` says which steps the original has.
All of that is about bytes. An editor of text also says the `encoding` of the original; a step names another one when the text has it from there on, and a save gives the original that of the saved step. The core keeps and returns it and does nothing by it, except
that a first request which is sent twice has to be the same in it, too. A record without one is that of an editor of bytes: `ui.textEdit` says so and leaves it alone.

**The claim.** One view may change the file. `POST .../claim` gives the claim to another one; every request of the first is refused from then on (`claimed`). Another user sees nothing of the record (`NOT_FOUND`).

**The save.** Under the lock of the file the core reads the file on the disk, all of it:

| On the disk                                      | What the save does                                                               |
| ------------------------------------------------ | -------------------------------------------------------------------------------- |
| the original                                     | `editFile` that expects the whole original                                       |
| nothing                                          | `writeFile` with the policy `skip`: one that appears meanwhile stays             |
| the text to save, or that of a save tried before | nothing to write: it is noted as saved                                           |
| anything else                                    | refuses with `changed` and the digest of what is there; it is never written over |

`take_plan` then makes a job of the plan or keeps it for the preview, as for a plan of the plugin. The mark `saving` with the id of the job and the last step is stored before the job is submitted, so a
core that is killed at any point finds it.

**The end of a save.** The coordinator tells its listeners of every job that ended (`on_job_ended`); `ChangedFiles` then looks for the mark, and once more after the start of the core. The recorded **step** decides, never the
status of the job, which also succeeds when it left the file alone. `done`: the saved text becomes the original and later steps stay; when there are none, the record goes. Without a `done` step the file is compared with the text, because a killed job may
have written it. Anything else clears the mark, keeps everything and tells the reason (`notSaved`). An interrupted job is cancelled first of all, also when it did write, so it does not write an old text later.
The text is never let go of before the disk keeps the file: a step is `done` only after the job synced the file and its folder, and a file that is only found with the text is synced by the core, one small file on a thread that may
block. When that fails, the text stays and the save counts as failed. A filesystem that knows no sync is taken at its word.
When the end cannot be noted (no room for the database), listing and reading answer the record as it is stored, and the next look notes it. A save that is asked for again while it runs answers the same job; a small edit
takes the fast lane of the coordinator, so it does not wait behind a large copy.

**A save that is previewed.** Its plan waits, and a save up to a later step, a discard or a replacement takes it back. Who starts a pending plan or takes it back holds its lock (`plan_locks`), so a plan that was
taken back never runs beside the newer save. A plan that was
discarded, or is found expired when somebody asks for it, ends its save at once, and the event tells the view (`plan_gone`). One that expires without a word is noticed by the next look at the record, by the maintenance at the latest, which is no look at
the plan and does not keep it from expiring. So a view never waits for a plan: a save that the user asks for again goes to the core, which answers the same plan or makes a new one. In the page the same plan stays as it is shown, and a newer one of the same text takes its place; a plan
of anything else is never replaced, and the save then counts as cancelled.

**What is written is what is shown.** A save brings the SHA-256 of the text as the page has it after that step. When the kept bytes give another one, nothing is written (`textDiffers`), the user reads why above the text, and the page puts its text in the
place of what is kept. That should never happen; it is there for a mistake anywhere between the letter and the disk.

**What is discarded is what was seen.** A discard of changes that somebody else typed names their last step (`lastStep`); when there are later ones it is refused, and they are shown and asked about again.

**How long.** `[changes] keepDays` (30) after the last step or the last time that a view showed the file, whichever is later. Clients name what they show with `changedFiles.inUse` when they connect and whenever it changes; that and a running save hold a
record, and the end of a save that is noted late counts as a use. `expire_unused` runs every 10 minutes, for the first time 10 minutes after the start: clients come back before it and say what they show, however long fdash was off. It ends the saves
that nobody ended, then looks at each old record once more under its lock before it goes. A record that is gone never comes back: the store refuses to update it.
Known: the days are those of the system's clock. One that jumps ahead by more than `keepDays` lets go of what no client shows.

The list of `GET /changed-files` says which of them an open client shows (`inUse`), so a page knows whether a claim it meets belongs to somebody who is there. The web app shows that list itself, in the
module `unsaved-changes` ([Modules](modules.md)).

**The page.** `ui.textEdit` of any plugin is drawn by fdash, and one `ChangedText` of web-core (`changed-texts/`) stands behind each. It is pure: the core, the time, the logic of the text (`rust/shared/text-edit-web`) and the area it writes to are ports.

| Part                                | What                                                                                                                       |
| ----------------------------------- | -------------------------------------------------------------------------------------------------------------------------- |
| `changed-texts.ts`                  | all texts that this window edits: what is in use, the mark and the question of a tab, whether the page may go              |
| `open-text.ts`                      | reads the file, or the original and the steps when the core has a record; an original with another digest is fetched again |
| `text-in-hand.ts`                   | the text as it is typed: input to steps, undo, redo, the letters its encoding lacks                                        |
| `text-sender.ts`, `kept-changes.ts` | steps to the core and what it answered: the record, the numbers, the same batch again after a lost connection              |
| `shown-text.ts`                     | puts another text, or none, in the place of the one that is shown                                                          |
| `text-tasks.ts`, `save-wanted.ts`   | save, "Edit here", "Load the new version", "Keep my text", Discard, one after another                                      |
| `text-standing.ts`, `core-news.ts`  | how the text stands with the core and the file, and what refusals and events mean for it                                   |
| `wanted-tasks.ts`, `tries.ts`       | what the user chose and gave up, and when something is tried again                                                         |
| `leaving.ts`, `discard.ts`          | what a page that goes away still sends, and whether it has to ask first; letting go of what is kept                        |
| `text-notice.ts`                    | what the line above the text says, the most urgent first                                                                   |

- **Only the user acts between two answers.** Everything that asks the core is a step of one loop, so no two requests of a text overlap. What a user can do meanwhile is safe by three rules, each in one place: a text that can be typed in is replaced only by
  `ShownText.#replace`, which asks at that very moment whether something is unsaved and then makes a question of it; what the user gives up cannot be typed in from the press of the button on, and an answer given long ago is not carried out on another text; what
  the core has not is at risk while anything else is asked of it or still to be understood. `two-views.test.ts` plays two views, another program, a broken line, cancelled plans, moved tabs and letters between a request and its answer in random order.
- **A number is one of its view.** Steps of another view have numbers that say nothing here, so only the bytes of the file tell what a save of theirs wrote.
- **A letter waits for nothing.** The text area has it, then the steps are made of it. The first steps go to the core at once, so there is a record as soon as something is unsaved; later ones a second after the first that waits, or at once from 16 KiB on.
- **The page asks before it goes** (`Platform.onLeaving`) while something typed is only in it: no record yet, no connection, a refused step, a save that runs, or more than its last request can carry. Else it sends the rest with a request that outlives it.
- **What the search found is marked over the text area** (`text-edit-marks.tsx` in ui-kit), as browsers show the selection of an area only while it has the focus: the current place and, fainter, all others, in the colours of the text viewer. It is a copy of only the lines in sight and some beyond (`text-edit-sight.ts`), which the browser names itself (`caretPositionFromPoint`; one that cannot is taken to show what is around the cursor), so the cost does not grow with the matches. It moves with the area's scrolling and is another one when that leaves it. `ChangedText` says what there is (`found`), anew with each change of the text; the current place is the selection, while it is a match, and stays in sight when the area gets smaller, as above the keyboard of a phone.
- **The view has a name of its own,** kept with the place of the text in the tab, and each page adds something to it. So the page that is loaded again knows the changes as its own when nobody shows them and goes on without a question; any other view finds "Here are unsaved changes from ...". A
  copy of a tab gets a name of its own. Two windows that were opened with the same stored tabs have the same name and still are two views.
- **A tab goes to another window only with everything kept.** What the core could not take (no connection, letters that the encoding lacks) would be lost, so the tab stays and a notice says why. A text whose tab is gone stays until the core has all of it.
- **The requests of a page that goes away** may have about 19,000 letters together (`LEAVE_LETTERS`), so that is a limit for all texts of the page.
- **When the logic of the text breaks,** what was typed counts as unsaved, and "Try again" goes on with it in a new one. Nothing replaces it by itself. A discard waits for the request that is under way, as that may still bring something to the core.
- **One step in the place of all has the newest number,** and a save that is wanted then goes up to there (`CoreNews.oneStep`).
- **A plugin could find out a text that is not saved yet** by searching it with `element.search` and counting the matches; that is accepted, as it may read the file that it edits.
- **A replacement is one step** (`EditedText::replace`), from the first match to the last, also for "Replace all": one undo takes it back, 20,000 matches are not 20,000 pieces, and the bytes between the matches stay as they were. It goes the way of a typed letter, so nothing else had to be said about keeping and saving it. One that would make the text longer than the page takes (512 KiB) changes nothing and is said.
- **What the core tells may come in any order.** The event of a save can come before its answer, and a refusal `changed` with the digest of the own text means that it was saved.
- **A file that cannot be changed is only read, and that is said before anything is typed:** one in a root that is read-only or in an archive, or one whose POSIX mode lets nobody write. More is not known without trying (the read-only mark of Windows, the rights of the
  user), so a save may still be refused, and then says `readOnly`. Changes that are kept of such a file stay; they are shown and can be discarded.
- **After the last step is saved the record is gone.** The next letter makes a new one over the saved text. When somebody changed the file in between the core refuses it (`changed`): the user is asked, and until the answer the text is only in the page, which says so before it goes.
- **A message to the plugin has no letter of the text,** only `ScreenTextEditNews`.

**What is never said.** No event, error or log line has bytes of the text; `Step`, `KeptText` and `Changes` show only sizes when they are printed.

**Limits.** 256 KiB for a file that is opened, 512 KiB for its text and for a file that a text is put on with `replaces`, 4 MiB for all steps, 5,000 steps in a request. `plans.maxWriteFileKilobytes` is a limit for what plugins bring and stops no save: a kept text can always be saved. A refusal changes nothing; over the limit of the steps the page puts one step in the place of all (`replaces`),
which is also how "Keep my text" puts the text on somebody else's version, in one transaction.
