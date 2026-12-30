# Plan: files open in the system's program (desktop app)

**Built on 2026-12-30 (steps 1 to 5, [ADR-0062](../adr/0062-files-open-in-the-systems-programs.md)), agreed with the owner the same day.** Open: step 6, the trials on Windows and on a real Linux computer (questions 3 to 5 below), and no conformance case: a server has no route that could be asked.

## What the user gets

In the desktop app Enter and a double click do with a file what the system would do. What fdash itself has for a file stays on F3 (View) and F4 (Edit), which can be given other keys on the page
"Keyboard shortcuts" like every command. On a server nothing changes: a program started there would have nowhere to show its window, and whoever reaches fdash could run anything.

| Action                      | Desktop app                                                                      | Server and web                        |
| --------------------------- | -------------------------------------------------------------------------------- | ------------------------------------- |
| Enter, double click: file   | The system opens it in its default program; a program starts                     | As today: the default viewer of fdash |
| Enter, double click: folder | As today, opens in fdash                                                         | As today                              |
| Enter on an archive         | As today, enters it like a folder (owner's decision)                             | As today                              |
| Enter on a file in a mount  | As today, the viewer of fdash: the system has no path to it                      | As today                              |
| F3, F4                      | Viewer and editor of fdash                                                       | The same                              |
| "Open with…"                | Also offers the default program, so that an archive can be opened in another one | As today                              |
| "Show in Explorer"          | New, in the menu of a file or folder ("Show in file manager" on Linux)           | Not offered                           |

- A symbolic link behaves as what it leads to, as elsewhere.
- No question before a start. Windows has warnings of its own for files from the internet.
- With no default program Windows asks itself. On Linux fdash says so and offers "Open with…".
- Several marked files: "Open in the default program" takes the file under the cursor only, as Enter does.

## Windows and Linux

| Action                   | Windows                                 | Linux                                                                                             |
| ------------------------ | --------------------------------------- | ------------------------------------------------------------------------------------------------- |
| Open in default program  | The shell, as a double click does       | `xdg-open`                                                                                        |
| Show in the file manager | Explorer with the item marked           | The desktop's file manager; on some desktops only its folder opens                                |
| Start a program          | The shell                               | A program with the right to run, AppImage among them, is started directly, in the folder it is in |
| Scripts                  | `.bat` and `.cmd` open their own window | Open as a text at first; running them in a terminal differs between desktops and may come later   |

The difference lives in one implementation for each system, as with hidden files, never in conditions at the callers.

## Rules of safety

1. **Only an act of the user starts something:** a key, a click or a menu of the app's own page. A plugin, its page, its described screen or a page's `invokeCommand` never does, not even indirectly. The system cannot tell the two
   apart, since all of fdash runs as the user.
2. **The window never sends a path of the system.** It sends the `VfsPath`; the core turns it into the real path, and so refuses what is in no root of fdash. What the user may open or run is left to the system.
3. No shell command line is put together from a name. The path is one argument.
4. A server does not offer the action and has no route for it.

## How it fits the code

- Brief section 14, rule 6 foresees it: native integrations go through the `Platform` port, and the interface hides them by `when`. The capabilities `openWithSystem` and `revealInOs` are in web-core already
  (`commands/when-context.ts`, both `false`), with the context value `canOpenWithSystem`.
- **web-core** decides what Enter does (`entry.open` in `commands/browse-commands.ts`): one rule from the capability and the kind of item, not a condition in a component. New commands: `entry.openWithSystem` and `entry.revealInOs`,
  without default keys, in the menu and in "Open with…".
- **The core** tells the real path of a `VfsPath` in a local root, with the check of access in the use case (ADR-0016). It must not become a route that a server answers.
- **The desktop app** (`apps/desktop/src/main`) opens, reveals and starts. It has to take the real path from the core and not from the page.
- A started program must outlive fdash and must not inherit its pipes or its data folder in the environment. An AppImage also puts its own libraries into the environment, which must not reach the started program.

## To find out first

1. How the main process gets the real path from the core: by a message of its own on the link between them, which the page cannot send or answer. Today the link carries the page's channels, so the way has to be designed.
2. How the act of the user is told apart from what a plugin page causes. The command must refuse a call that came by `invokeCommand` of a page.
3. Whether a program opened by Electron comes to the front on Windows, and what is left of the focus in fdash.
4. Names that are not valid Unicode, and paths longer than 260 characters on Windows: whether the shell takes them. If not, a clear message.
5. A real Linux computer, before the release: `xdg-open`, the file manager and an AppImage cannot be proved in a container.

## Steps

1. **Brief first:** the row "Enter" of section 11 and rule 6 of section 14 say what the table above says (agreed by the owner on 2026-12-30), and an ADR holds the rules of safety and the way of the real path.
2. The core and the desktop app: open and reveal, on both systems, behind the port. A fake in memory for tests.
3. web-core and the menus: what Enter does, the two commands, "Open with…", texts of failures.
4. Starting programs on Linux.
5. Tests: units of the rule for Enter with and without the capability; that a page of a plugin cannot reach it; e2e of the desktop app with an implementation that only records what it was asked to open, so that no test starts a real
   program; the conformance suite proves that a server has nothing of it.
6. A beta for the owner to try on Windows, then Linux.

## Left out

- Files inside archives: they would have to be unpacked to a temporary folder, and changes would not come back.
- "Always open this kind in fdash", a choice for each extension that turns Enter back: only if it is missed.
- Running a script on a server as a job with its output: another feature, much larger, not planned.
