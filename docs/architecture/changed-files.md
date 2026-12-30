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
The file has the encoding of its original; a step names another one when the text has it from there on, and a save gives the original that of the saved step.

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
taken back never runs beside the newer save. A plan that was discarded or expired is noticed by the next look at the record, by the maintenance at the latest, which is no look at the plan and does not keep it from expiring.

**How long.** `[changes] keepDays` (30) after the last step or the last time that a view showed the file, whichever is later. Clients name what they show with `changedFiles.inUse` when they connect and whenever it changes; that and a running save hold a
record, and the end of a save that is noted late counts as a use. `expire_unused` runs every 10 minutes, for the first time 10 minutes after the start: clients come back before it and say what they show, however long fdash was off. It ends the saves
that nobody ended, then looks at each old record once more under its lock before it goes. A record that is gone never comes back: the store refuses to update it.
Known: the days are those of the system's clock. One that jumps ahead by more than `keepDays` lets go of what no client shows.

**What is never said.** No event, error or log line has bytes of the text; `Step`, `KeptText` and `Changes` show only sizes when they are printed.

**Limits.** 256 KiB for a file that is opened, 512 KiB for its text and for a file that a text is put on with `replaces`, 4 MiB for all steps, 5,000 steps in a request. `plans.maxWriteFileKilobytes` is a limit for what plugins bring and stops no save: a kept text can always be saved. A refusal changes nothing; over the limit of the steps the page puts one step in the place of all (`replaces`),
which is also how "Keep my text" puts the text on somebody else's version, in one transaction.
