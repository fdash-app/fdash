# Plan: a manager of locations (folders and disks)

The owner named the settings page "Locations" (2026-12-31): new texts for users say "location" for what is connected or a drive; the code
keeps "root" and the module its id `roots-manager`. The button that part 3 adds is "Add location".

**Wanted by the owner (2026-12-30), not begun. Building it needs the owner's word.** The owner asked for a manager of the connected folders and disks, with disks that come and go, such as USB. The rest here is a proposal.
What is said of today was read in the code and the documents; nothing was tried.

## State

The owner approved building it part by part; each part is finished and committed before the next.

| Part | What                                                        | State     | Commit    |
| ---- | ----------------------------------------------------------- | --------- | --------- |
| 1    | The page, hiding and own names, of the roots that exist     | done      | 385b06f4c |
| 2    | Brief, ADR, the core connects folders while it runs         | not begun |           |
| 3    | Connecting a folder on the page                             | not begun |           |
| 4    | Disks that come and go by themselves, an icon for USB disks | not begun |           |
| 5    | Identity of a removable disk                                | not begun |           |
| 6    | Eject                                                       | not begun |           |
| 7    | Mounted folders of a server on offer                        | not begun |           |

**How part 1 is built.** Not done in it: "Hide" has no menu on a phone (a long press on a root opens none) and a root
that is not reachable is listed like any other (the API does not say so). Module `roots-manager` (contracts: the per-user document `roots-manager`, one record per root id with
`hidden` and `name`; web-core: the rules and the command that hides; apps/web: the settings page). The core has two generic
extension points and nothing of the feature: `CoreModule.rootPresentations` (applied once, where the list of roots enters the
app, `useRoots`, giving `AppRoot`s with the shown name and a `hidden` mark) and `ModuleInstance.settingsPage`. Views that offer
a choice of roots ask `offeredRoots`; names are looked up in the whole list.

## What is missing today

- **Folders are connected only by hand:** `[[roots]]` in `fdash.toml` or `FDASH_ROOTS`, read once at the start. The app never writes them (brief 10.1), so a new folder means editing a file and a restart.
- **Drives come by themselves only in the desktop app** ([ADR-0044](../adr/0044-drives-as-roots-of-the-desktop-app.md)): on Windows every letter, on Linux the one root `/`, in which a stick has to be looked for. A server offers none.
- **Nobody hears of a stick at once.** The list of drives is asked for anew when the window gets the focus back or on a reload.
- **A letter is not a disk.** Bookmarks and tabs know `E:`, whatever is in it. Only jobs keep the number of the disk.
- **Nothing ejects a disk,** and nothing says that fdash itself still holds something on it.
- **A path pasted on a Windows server without drives** is refused, also when it lies in a connected folder ([addresses.md](../architecture/addresses.md#paths-a-person-reads-and-types)). The owner said on 2026-12-30 that this is no problem now; it belongs here.

## What the user gets

A page "Locations" in the settings, and a way to it from the choice of a root:

| Part                  | What it offers                                                                                                         |
| --------------------- | ---------------------------------------------------------------------------------------------------------------------- |
| Connected folders     | Add, rename, read-only or writable, order, disconnect. Disconnecting never deletes a file, and the page says so        |
| Folders of the file   | Those of `fdash.toml` and `FDASH_ROOTS` are listed too, marked as set by the administrator, and cannot be changed here |
| Disks of the machine  | Which are shown; the name of the volume, free space, removable or not; hiding one                                      |
| Removable disks       | Appear and disappear by themselves in every open window, without a reload; "Eject" where the system can                |
| A folder that is gone | Stays in the list with its reason and works again when it is back, as drives do today                                  |

All of it applies at once, without a restart.

**Hiding is simple** (the owner asked for it on 2026-12-31). Proposal: a switch beside every disk and folder on the page, and "Hide" in the menu of an item where a
root is chosen. It only leaves the item out of the choice: nothing is disconnected, and bookmarks, open tabs and jobs there go on working. The page always lists the
hidden ones, so they can be shown again. It is a setting of the user, kept by the id of the root; a new disk is shown.

## Decided by what exists

1. A root is known by its id, which addresses, bookmarks, tabs and jobs keep. The id of a connected folder never changes when it is renamed, and an id is never given again to another folder.
2. `fdash.toml` stays the administrator's file: fdash does not write it. What is connected in the app is a stored file of its own, with `schemaVersion` and a revision, written only by the server process.
3. Jobs that wait or run for a root that is disconnected: the question before it names them. A disk that changed is refused as today (`otherDisk`).
4. Every change asks the `AccessPolicy` for `manage` (ADR-0016), and a deny-all test covers the routes.
5. What differs between systems lives in adapters behind the port `Drives`: letters and volumes on Windows, mounts on Linux.
6. Nothing is written to a disk to find out what it can do.

## Servers

Decided by the owner on 2026-12-31: **fdash does not limit which folders may be connected**, on a server as in the desktop app. What it can reach is
decided by the rights it runs with, and in Docker, where a server practically always runs, by what is mounted. Checking that is not the job of fdash.

- The user mounts folders in Docker, works in them freely as far as the rights go, and names them in the app as the configuration can today.
- Proposal: the page offers the folders mounted into the container by itself, as it offers disks elsewhere, so that no path has to be typed.
- The documentation says plainly that whoever gets through the proxy can connect everything the process may read, which matters most without Docker.
- A stick plugged in later is seen in a container only when its parent was mounted with propagation, which the documentation has to say; it needs a trial.

## Questions for the owner before the start

Answered on 2026-12-31: yes to all three. In addition, USB disks must look different from ordinary disks, with an icon of their own on both systems.

| Question                                       | Proposal                                                                                                                                          |
| ---------------------------------------------- | ------------------------------------------------------------------------------------------------------------------------------------------------- |
| Does a bookmark follow the disk or the letter? | The disk, for removable ones: with another disk in the letter it says which one is missing. Costs a change of stored paths or a field beside them |
| Network shares (`\\server\share`)              | A later step: as a connected folder on Windows with the rights the user has there; fdash stores no passwords                                      |
| Disks on Linux in the desktop app              | Mounts below `/media`, `/run/media` and `/mnt` as roots of their own, beside `/`                                                                  |

## Steps

1. **Brief and ADR:** brief 5.1, 10.1, 13 and 14 say today that roots are fixed for the life of the process and read-only for the app. An ADR for connected folders, an amendment of ADR-0044 for removable disks.
2. **Core:** the registry takes changes while it runs. Today `configured` roots are set when it opens, and only drives change (`LocalRootRegistry`, which replaces its `Reach` as a whole, so calls that run keep theirs). A stored file, use cases and routes to list, connect,
   change and disconnect. An event tells every window that the roots changed.
3. **Web app:** the page in the settings, as a feature module, with a picker of folders for the desktop app.
4. **Disks that come and go:** the system tells of changes instead of being asked, on Windows by its device messages, on Linux by its list of mounts. Without polling. The same event as in step 2.
5. **Identity of a removable disk** and, if wanted, bookmarks that follow it.
6. **Eject:** fdash first lets go of what it holds there (listings, viewers, watched folders, jobs), then asks the system. On Linux through the desktop's service for disks.
7. **Servers:** the mounted folders on offer, the documentation for Docker, and pasted Windows paths that lie in a connected folder.
8. **Network shares,** if wanted.

Steps 1 to 3 are useful alone; 4 and 6 are what makes sticks comfortable.

## To try before building

- Whether the core, a process without a window, gets device messages on Windows, or whether the desktop app has to hand them on.
- What a listing, an open viewer and a running job do when a stick is pulled out, on both systems.
- Which open handles of fdash and its workers keep Windows from ejecting.
- Mount propagation into a container.

Trials use virtual disks made for them or a stick the owner lends, never the owner's disks.
