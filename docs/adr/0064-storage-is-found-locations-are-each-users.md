# ADR-0064: Storage is found by fdash, Locations are each user's

- **Status:** Accepted (owner 2026-12-31)
- **Date:** 2026-12-31

## Context

Roots stood in `fdash.toml` (`[[roots]]`) or `FDASH_ROOTS`, so a folder was mounted into the container and then named
a second time for fdash, and only whoever edits that file could say what a user sees first. The desktop app already
showed the drives by itself (ADR-0044).

## Decision

Two layers, each in one place.

- **Storage** is what fdash can reach. The core finds it and **nothing sets it**. In the image it is every folder
  mounted into the container, read at the start from `/proc/self/mountinfo`: folders only, the outermost of nested
  mounts, none of the system and not fdash's own (`/config` and the app); a read-only mount is read-only. Elsewhere,
  on a server as in the desktop app, it is the drives of the machine (ADR-0044). Each is a root; its id comes from the
  name of its folder (`/data/media` is `media`), so ids do not depend on the order of the mounts.
- **Locations** are what a user sees first: each user's own list over the storage (`users/<id>/locations.json`). A root
  of the storage can be renamed and hidden, and any folder in it can be added under a name. A Location is a link: it
  opens the real folder, and it gives no right to anything.

Where the storage comes from is one value that whoever starts the core sets (`FDASH_STORAGE`: `drives`, `mounts`, or a
list of folders for tests and development). It is no setting for users: the image presets `mounts`.

## Alternatives considered

- **Keeping `[[roots]]` beside the found storage:** two places say the same, and they disagree.
- **Folders connected in the app, one list for the instance** (built, then given up; branch
  `backup/locations-in-core`): the server would let a browser say what it may reach, and users would share one list
  although each wants their own.
- **Locations as the border of access:** rights belong to the storage (ADR-0016), where one item has one path. A list
  a user edits must not grant anything.

## Consequences

- A server started without Docker shows every drive its user may read, and what it may write is up to the rights of
  that user. Whoever wants less runs the image and mounts less.
- `[[roots]]`, `FDASH_ROOTS` and `desktop.drives` are gone, without a migration. A folder mounted at `/data/media`
  keeps the id `media`, so stored paths stay.
- Whoever starts a core for a test must set `FDASH_STORAGE`, or the test sees the disks of the machine
  (docs/testing.md "Storage of a test core").
