# ADR-0062: Files open in the system's programs in the desktop app

- **Status:** Accepted
- **Date:** 2026-12-30

## Context

In the desktop app the owner expects Enter and a double click to do with a file what they do elsewhere on the computer (owner, 2026-12-30). Starting programs is the most dangerous thing fdash can be asked to do, and
all of the app runs as the user, so the system cannot tell an act of the user from one of a plugin.

## Decision

**What opens.** With the capability `openWithSystem`, Enter and a double click give a file to the system, unless it lies in a mount or a VFS provider opens it as a folder; a link acts as its target. One rule in web-core
(`open-file.ts`, `system-open.ts`) decides. `entry.openWithSystem` and `entry.revealInOs` are commands without default keys; "Open with…" offers the default program too.

**Only an act of the user.** The commands are run by keys, clicks and menus of the app's own page. A plugin page runs only its plugin's commands, a plugin's result has no such action, and a plugin page is a frame without
the preload's bridge. The main process answers only the main frame of a window at `fdash://app/` and checks the message by its schema (`DesktopOpenItemSchema`).

**No held key.** A command that says `runsOnHeldKey: false` (`entry.open`, `entry.openWithSystem`, `entry.revealInOs`) is not run by the repeats of a held key, so that a held Enter starts nothing over and over; the filter's
Enter takes none either. A macro key's presses stay presses (ui-kit `heldKeyTracker`). Holding Enter therefore no longer walks through folders, in the web app too.

**The real path.** The page sends a `VfsPath`, never a path of the system. The main process asks the core with `item.locate` on the link between them; the window's channel and the HTTP API have no such message, so no page
can learn a real path. The core answers through `LocateItem`: the access policy is asked, only local roots answer, a mount, a name that is no text and a link that leads out of its root or nowhere are refused. The path of
a link is that of the link, which the system follows.

**The way back.** `item.identify` on the same link, again no page's and not HTTP's, takes up to as many paths of the system as a plan takes sources and answers each with a `VfsPath` or a reason: `outside` every root,
`gone`, `denied`, `unsupported` or `failed`. `IdentifyItems` asks the access policy. The path is compared as text, by the case rule of the root; long and UNC forms of Windows are read; the innermost root wins,
a configured one before a drive. `..`, relative and device paths are refused, and so is an item that a link would lead out of its root to. Not covered: short 8.3 names are not expanded, a root that is configured
through a link or a mapped drive does not match the other way of naming it, and names that are no valid text do not travel (Windows cannot use them at all, Linux ones are no JSON text).

**The system.** One interface, `SystemActions`, with one implementation for each system, chosen in one place. No command line is put together from a name. Windows gives everything to the shell. Linux opens and shows with the
desktop's programs; a file with the right to run whose first bytes say ELF (an AppImage too) is started directly, without a shell, detached, in its folder, without what fdash, its AppImage and Electron put into the
environment. Scripts open as texts.

**Tests** never ask the system: the app of the repository, never a packaged one, writes what it would ask into the file named by `FDASH_DESKTOP_SYSTEM_RECORD`.

## Alternatives considered

- A route of the core that opens the file: every server would have it, and whoever reaches fdash could start programs.
- A route that tells real paths, asked by the page: a page, and whatever gets into it, would learn the layout of the disk.
- A question before a start: it would be clicked away, and Windows warns of files from the internet itself.

## Consequences

The core's port `Platform`, which nothing implemented, is replaced by `ItemLocator`: the core opens nothing, the desktop app does. On Linux `xdg-open` gets the environment of the app; only a program that fdash starts itself
gets a cleaned one. `xdg-open`, the file manager and an AppImage need a trial on a real Linux computer before a release.
