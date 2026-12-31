# Plan: storage and Locations

**Decided by the owner on 2026-12-31** and built part by part. It replaces what this plan and part 2 had before (folders connected in the core, one list for the
instance); that code is on the branch `backup/locations-in-core` and does not come back.

## Two layers, each in one place

|                       | Storage                                                        | Locations                                                |
| --------------------- | -------------------------------------------------------------- | -------------------------------------------------------- |
| What it is            | The disks, and in Docker the mounted folders. The core's roots | What a user sees first: names and links into the storage |
| Who says so           | fdash finds it by itself. It is **set nowhere**                | Each user, on the settings page "Locations"              |
| How often it is known | Once, for everybody                                            | A list of each user                                      |
| Where it is kept      | Nowhere                                                        | `users/<id>/locations.json`, from the first change on    |

### Storage

- In Docker every folder mounted into the container. Elsewhere, on a server as in the desktop app, the drives as the desktop app has them
  ([ADR-0044](../adr/0044-drives-as-roots-of-the-desktop-app.md)).
- `[[roots]]` in `fdash.toml`, `FDASH_ROOTS` and `drives` below `[desktop]` go, without a migration or a warning. `fdash.toml` keeps the server's settings and stays optional.
- What must not be changed is mounted read-only (`:ro`); otherwise the rights of the process decide. fdash limits nothing itself.
- Rights of users to a storage would have their place here one day. Locations never give a right to anything.

### Locations

- Without a file a user sees every storage. A storage is renamed and hidden; a new one always appears.
- **Any folder** can be added, also one deep in a storage, chosen with the picker that exists. It has a name of its own, is renamed, hidden and removed. Removing touches no file.
- A location is only a link: opening it goes to the real folder, and "up" to its real parent.
- Bookmarks stay a list of their own; joining the two is possible later and not planned.

## State

| Part | What                                                                                  | State                                 | Commit                            |
| ---- | ------------------------------------------------------------------------------------- | ------------------------------------- | --------------------------------- |
| 1    | The page, hiding and names                                                            | done                                  |                                   |
| 2    | Storage is found: mounts in Docker, drives elsewhere; no setting                      | done                                  | 94804ca05, 363d03619, 3f44c591b   |
| 3    | Locations of the user: folders of one's own                                           | done                                  | 3e8720e80, d3ee39ea4 and the docs |
| 4    | Disks that come and go by themselves; USB disks have their own icon                   | not begun, **needs the owner's word** |                                   |
| 5    | A bookmark or location belongs to the particular stick, not the letter (decided: yes) | not begun, needs the owner's word     |                                   |
| 6    | Eject                                                                                 | not begun, needs the owner's word     |                                   |
| 7    | Network shares as storage, without stored passwords (decided: later)                  | not begun, needs the owner's word     |                                   |

## Pieces of parts 2 and 3

One commit each, each with `pnpm check` at exit 0.

- [x] 2a: mountinfo into storage folders (pure, `adapters/src/vfs/mounts.rs`, ids from names).
- [x] 2b: `FDASH_STORAGE` (`drives`, `mounts`, a list); `[[roots]]`, `FDASH_ROOTS`, `desktop.drives` and the `fdash.yaml` warning go; every harness sets the variable; `GET /roots` `home`; conformance.
- [x] 2c: the app says that nothing is mounted.
- [x] 3a: module `locations` (was `roots-manager`): records by path, the offered list made in one place (`useRoots`).
- [x] 3b: the page adds, renames, removes and hides folders; a location whose storage is gone says so; e2e.
- [x] 3c: ADR-0064, brief, README, changelogs, docs.

On Linux a disk that is mounted gets an entry of its own beside `/`, as a drive has on Windows (decided); it belongs to part 4.

## To try before parts 4 to 6

- Whether the core, a process without a window, gets device messages on Windows, or whether the desktop app has to hand them on.
- What a listing, an open viewer and a running job do when a stick is pulled out, on both systems, and which handles of fdash keep Windows from ejecting.
- Mounts that appear in a container later (propagation).

Trials use virtual disks made for them or a stick the owner lends, never the owner's disks. Nothing is written to a disk to find out what it can do.
