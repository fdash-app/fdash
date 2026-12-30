# Plan: the clipboard and the menu of the system (desktop app)

**For the future, not begun. Building it needs the owner's word.** The owner asked on 2026-12-30 what a native menu would mean and wanted the answer kept as a plan. All of it is a proposal. What is said of Windows is from general knowledge
and was not tried; what is said of fdash was read in its documents.

Two parts that do not need each other. **The clipboard comes first:** it is used more often and costs less.

## Part A: one clipboard with the system

Files copied in Explorer can be pasted in fdash, and the other way round.

- **From the system into fdash:** Ctrl+V in a panel takes the files of the system's clipboard and makes a job of them, with progress, conflicts and undo as for any copy. A cut becomes a move.
- **From fdash to the system:** Ctrl+C and Ctrl+X also put the files into the system's clipboard. Who pastes them in Explorer copies by Explorer, without a job of fdash.
- **Today** Copy and Cut make a draft in the core (`JobDraft`, [stored-state.md](../architecture/stored-state.md)), which every window and device of the user sees and which survives a restart. That stays.
- **Ctrl+V takes the files that were copied last, wherever that was** (the owner, 2026-12-30). The clipboard of Windows has no time, but a number that grows with every change (`GetClipboardSequenceNumber`). fdash keeps the number it had
  after its own Copy or Cut beside the draft:
  - The same number: the last copy was that of fdash, its draft is pasted.
  - Another number, and files in the clipboard: they were copied later, they are pasted.
  - Another number and no files, such as a text: the draft of fdash is still the last copy of files.
  - Files in an archive cannot go into the clipboard; the number is kept all the same, so the order holds.
  - The number begins again after signing out, when the clipboard is empty: files in it are then newer than the draft. A number of another session must not count as the same, so the session is kept with it.
- **Cut** from Explorer is a move, after which fdash empties the clipboard, so that nothing is pasted twice. What was cut in fdash and pasted in Explorer is moved by Explorer: the draft has to notice that its files are gone.
- **A copy must not hang as a waiting job** (the owner asked, 2026-12-30). fdash cannot tell that Explorer pasted a copy: that somebody read the clipboard is no sign, as its history reads it too. So in the desktop app a copy or cut is shown as
  what is in the clipboard ("In the clipboard: 5 items"), not among the waiting jobs, and goes when other files are copied anywhere, when it is pasted in fdash, or when the files of a cut are gone. Templates of plugins that wait for a folder stay
  waiting jobs, and so do copies on a server, where one device copies and another pastes. A proposal.
- The clipboard is read and written by the core (`fdash-os`), as Electron does not handle a list of files well. The native app can use it too.
- Only files with a path of the system take part, not those inside archives. The paths of the system never reach the page, as in [ADR-0062](../adr/0062-files-open-in-the-systems-programs.md); here the way back is needed too, from a path of the
  system to a `VfsPath`. A file in no root of fdash is refused with a clear message.
- Linux has the same idea with formats that differ between desktops; it comes after Windows.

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

1. **Clipboard on Windows:** the rule for Ctrl+V, copy and cut in both directions, reading and writing in the core, the way from a path of the system to a `VfsPath` in the core, tests with a recorder in place of the real clipboard. An ADR.
2. Try it for some days, then the clipboard on Linux.
3. **A trial of the menu,** thrown away afterwards: the program in Rust shows the menu for an invented file. It has to answer the questions below.
4. The menu, only if the trial is good.

## To try before the menu

- Whether a menu of another process stands over fdash's window, takes the keys and closes with a click beside it.
- How long it takes to open on a computer with common extensions, and whether keeping the program running helps without holding files.
- Whether the known entries can be told apart reliably, also in a Czech Windows (by their name for programs, not by the text).
- What happens with an entry that opens a window of its own and lives on after the menu.

No test fills the owner's clipboard, shows a menu on the owner's screen or touches the owner's files.
