# Plan: the clipboard and the menu of the system (desktop app)

**Part A was approved on 2026-12-31 and is built in the steps below; part B waits for the owner's word.** The owner asked on 2026-12-30 what a native menu would mean and wanted the answer kept as a plan. What is not marked as the owner's is a proposal. What is said of Windows is from general knowledge
and was not tried; what is said of fdash was read in its documents.

Two parts that do not need each other. **The clipboard comes first:** it is used more often and costs less.

## Part A: one clipboard with the system

Files copied in Explorer can be pasted in fdash, and the other way round.

- **From the system into fdash:** Ctrl+V in a panel takes the files of the system's clipboard and makes a job of them, with progress, conflicts and undo as for any copy. A cut becomes a move.
- **From fdash to the system:** Ctrl+C and Ctrl+X also put the files into the system's clipboard. Who pastes them in Explorer copies by Explorer, without a job of fdash.
- **Today** Copy and Cut make a draft in the core (`JobDraft`, [stored-state.md](../architecture/stored-state.md)), which every window and device of the user sees and which survives a restart. That stays in the browser.
- **Ctrl+V takes the files that were copied last, wherever that was** (the owner, 2026-12-30): in the desktop app these are the files in the clipboard of the system.
- **Cut** from Explorer is a move, after which fdash empties the clipboard, so that nothing is pasted twice. What was cut in fdash and pasted in Explorer is moved by Explorer.
- **The desktop app shows neither a waiting job nor a lasting note after a copy or cut** (the owner, 2026-12-31), only a message that goes by itself ("5 items copied"), as the app has already. A program that pasted cannot be relied on to
  say so on every system, least of all on Linux, so whatever stays would hang there. The job begins with the paste in fdash; another Ctrl+V makes another job, as the files are still in the clipboard.
- **In the browser all stays as it is:** a copy waits with the jobs. A page cannot use the files of the system's clipboard, and one device copies there and another pastes. Which of the two holds is a capability of the platform, not a
  condition in components. Templates of plugins that wait for a folder stay waiting jobs everywhere.
- **Adding to a copy goes everywhere** (the owner, 2026-12-31): a new copy or cut replaces the last, as in every other program, so at most one waits. The question "New clipboard" or "Add to existing" and its route go with it.
- **The waiting tile of the browser and the phone stays** (the owner finds it elegant there): what is copied is seen, and Start pastes it in the folder shown. The rule behind the difference: a tile is shown where fdash knows for certain that
  the copy was pasted, which it does for its own clipboard and not for that of the system.
- Weighed and left: keeping the browser's copy in the browser instead of the core. Pasting on another device is worth little, but the tile would look the same, and waiting jobs stay in the core for plugins anyway.
- **Two records in the clipboard at once** (a proposal): one of our own with each `VfsPath` and the id of this fdash, always, and the list of files for other programs, when all of them have a path of the system. A paste in fdash takes the first, so
  files inside an archive are no exception and nothing is remembered beside the clipboard. To be tried: whether both can be written together on each system.
- **Files inside an archive can be pasted in other programs too, on every system** (the owner, 2026-12-31), and it is solved for them first. Until that step is done they are pasted only in fdash and the message after the copy says so.
- **Network disks** (the owner wants them later, and pasting from them in other programs): one that the system mounted has a path of the system, so it takes part in both directions. Proposed first, with the
  [manager of folders and disks](roots-manager-plan.md). One that fdash connects itself has none, like a
  file in an archive, and uses what was made for archives.
- **Files without a path of the system:** the app offers any `VfsPath` of which the core can read the content, and asks nothing about archives, so a new kind of disk needs nothing here. The content is fetched only when the other program reads it. Both systems have a way, so the user sees the same:
  - Windows: a description of the files and a stream for each (`CFSTR_FILEDESCRIPTOR`, `CFSTR_FILECONTENTS`; Microsoft asks programs that take files to handle them, not all do).
  - Linux: a folder of FUSE that holds what was copied, its paths in the clipboard. gnome-remote-desktop does so for files of the other computer. Whether it works in every package of ours is to be tried.
  - Both need fdash to run until the paste ends, and the other program shows the progress. Fetching everything into a temporary folder at the copy is the poor way: it has to be whole before the paste, which fdash neither starts nor sees.
- **The app reads and writes the clipboard, never the core** (the owner's idea, 2026-12-31). The clipboard belongs to the computer the user sits at, and the core knows nothing of it, as with opening files (ADR-0062). In the app: a port beside
  `SystemActions` (read the files, write files), with one implementation for each system and a recorder for tests. The core does one thing, the same on every system: it turns a `VfsPath` into a path of the system and back.
- Electron itself probably cannot write a list of files on Windows, so a small native part of ours belongs to the Windows implementation, a process of its own started by the app. The native app has its own implementation of the port.
- In the page the clipboard is one interface (`ClipboardActions` of web-core) with two implementations, drafts and the clipboard of the system, chosen once by a capability of the platform (as `openWithSystem`). An architecture check keeps other
  code from asking which one it is.
- The paths of the system never reach the page, as in [ADR-0062](../adr/0062-files-open-in-the-systems-programs.md); here the way back is needed too, from a path of the
  system to a `VfsPath`. A file in no root of fdash is refused with a clear message.
- Linux has the same idea with formats that differ between desktops; it comes after Windows. Wayland lets only a program with the active window change the clipboard, one more reason for the app to do it.

## Part B: the menu of Windows beside ours

**Our menu stays the main one.** It has what the system does not know (plugins, viewers, the editor, bookmarks, the other panel), works inside archives and is the same on Linux and in the browser. The system's menu adds what fdash will never
have itself: 7-Zip, Git, the antivirus, "Send to", "Properties".

- "Windows menu…" at the end of our menu, and a shortcut with the mouse. The right button has a device setting already (`rightButton`: it marks, or it opens the menu), so the shortcut has to fit both. Who wants the system's menu always can set it there.
- A new place for a command, not a condition in components. Offered by a capability, as `openWithSystem` is; not offered on Linux, in archives and on a server.

### What happens with Copy, Delete and the like

They do not escape our jobs. "Copy" and "Cut" of that menu copy nothing, they only fill the clipboard. Whoever shows the menu learns which entry was chosen, and can carry out the known ones itself: copy, cut, paste, delete and rename go to fdash's own
commands, so they are jobs with progress and undo.

**What a foreign entry does stays outside:** "Extract here" of 7-Zip runs without a job, progress or undo of fdash. The list shows the result when it is loaded again.

### Limits

| Limit                            | What it means                                                                                                                                                   |
| -------------------------------- | --------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| Electron cannot show it          | A small program in Rust is needed. The native app could use most of it                                                                                          |
| Extensions run where the menu is | A bad one hangs or crashes that process, so it must be one of its own that can be killed ([AGENTS.md](../../AGENTS.md), principle 3), never the app or the core |
| Windows 11                       | Programs other than Explorer probably get only the classic menu, not the new one                                                                                |
| Speed                            | Extensions are loaded first, so it can open noticeably later than ours                                                                                          |
| Several items                    | They have to be in one folder, as they are in a panel                                                                                                           |

## Safety

The rules of ADR-0062 hold: only an act of the user, never a plugin or its page; the page sends a `VfsPath` and never sees a path of the system; no command line is put together from a name.

## Steps

The owner said go for the clipboard (Part A) on 2026-12-31, and to count on the work being cut off at any time. So each step ends in one commit that passes `pnpm check`, leaves fdash whole and could be released as it is. A step that is
not finished is thrown away or kept as a `wip` commit, never half merged. After each step the table "State" below is brought up to date in the same commit. Part B (the menu) is not approved.

| Step | What                             | Seen by users                                 | Where                                                                                                                                                                          |
| ---- | -------------------------------- | --------------------------------------------- | ------------------------------------------------------------------------------------------------------------------------------------------------------------------------------ |
| 1    | A new copy replaces the last     | The question "New clipboard" or "Add" is gone | web-core `clipboard/`, `draft-choice-dialog.tsx`, the route that adds, use case `drafts.rs` (the earlier clipboard draft goes in the same step on the coordinator), brief 11.5 |
| 2    | One interface of the clipboard   | Nothing                                       | `ClipboardActions` becomes copy, cut, paste, whether a paste can be offered; drafts are its first implementation; the architecture check                                       |
| 3    | Paths of the system to `VfsPath` | Nothing                                       | The way back beside `LocateItem` (ADR-0062) in the core, link messages, conformance cases; refused with a reason: in no root, gone                                             |
| 4    | The native helper on Windows     | Nothing                                       | Calls in `fdash-os`, a small executable of its own started by the desktop app, the port beside `SystemActions`, a recorder, packaging; the ADR                                 |
| 5    | The clipboard of the system      | Copy and paste between fdash and Explorer     | The second implementation in the page, the capability, messages, changelog, `docs/architecture/desktop.md`                                                                     |
| 6    | Files inside archives, Windows   | Copy in an archive, paste in Explorer         | The helper gives descriptions and streams; the content comes from the core through the app. To be tried: a large file, many files, a cancelled paste, fdash closed meanwhile   |
| 7    | Linux                            | The same there                                | Formats of GNOME and KDE, Wayland, the folder of FUSE. Needs a real Linux computer                                                                                             |

Steps 1 and 2 need nothing of Windows and are worth having alone. Step 5 is the first that brings the feature; if the work ends before it, 3 and 4 stay on their branch.

### Decisions for the steps

- **What is in the system's clipboard holds, nothing else is remembered.** This replaces the number compared after a copy: as the desktop app makes no draft, the files copied last are those in the clipboard. A text copied later replaces them, as in every program.
- **Paste is offered in every writable folder** in the desktop app, without reading the clipboard before. With no files in it, a message says so.
- A cut that was pasted in fdash empties the clipboard, if it still holds the same. A cut pasted in Explorer is moved by Explorer.
- The page never sees a path of the system. It sends and gets `VfsPath`; the app and the core translate.
- The helper is a process of its own: a program that reads slowly or an error in it must stop neither the window nor the core. It gets messages over stdin and stdout, checked by schemas of `contracts`, and no command line made from names. Its size counts in the package, not in `fdash-server`.
- **Tests never touch the clipboard of who runs them.** All but the helper's calls use the recorder. The real calls are tested in CI alone, where the clipboard is nobody's ([ADR-0063](../adr/0063-the-clipboard-of-the-system.md)). A hidden desktop is not enough, it shares the clipboard.

### State

| Step | State                    | Note                                                                                                                                                                                                                                                                            |
| ---- | ------------------------ | ------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| 1    | done                     | HTTP API 8.0.0: the route that added to a draft is gone, so the line 7 is dropped                                                                                                                                                                                               |
| 2    | done                     | `job.discard` is now a job action, so its failure is said as that of a job, not of the clipboard                                                                                                                                                                                |
| 3    | done                     | `item.identify` on the desktop link only; no conformance cases, as `item.locate` has none (adapter and link tests); the app does not send it before step 5                                                                                                                      |
| 4    | done                     | ADR-0063; nothing calls the port yet. The real calls are tested in CI alone                                                                                                                                                                                                     |
| 5    | done                     | Windows only; 10,000 items: copy 1.4 s, paste to job 2.9 s (from source, 2026-12-31). The real clipboard is still to be tried by hand                                                                                                                                           |
| 6    | done                     | ADR-0063; a cut of such items stays fdash's. Pasting an offer in Explorer itself is still to be tried by hand                                                                                                                                                                   |
| 7    | waits for the native app | Tried in a container on 2026-12-31, answers in [spikes/linux-clipboard](../../spikes/linux-clipboard/README.md): it works, and on Wayland the program with the window has to write. Code in the Electron app would be thrown away with it, so Linux keeps the drafts until then |

After step 7, only with a new yes of the owner: a trial of the menu, thrown away afterwards, in which a program in Rust shows the menu for an invented file and answers the questions below; then the menu, only if the trial is good.

## To try before the menu

- Whether a menu of another process stands over fdash's window, takes the keys and closes with a click beside it.
- How long it takes to open on a computer with common extensions, and whether keeping the program running helps without holding files.
- Whether the known entries can be told apart reliably, also in a Czech Windows (by their name for programs, not by the text).
- What happens with an entry that opens a window of its own and lives on after the menu.

No test fills the owner's clipboard, shows a menu on the owner's screen or touches the owner's files.
