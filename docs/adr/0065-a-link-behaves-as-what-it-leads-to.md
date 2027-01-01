# ADR-0065: A link behaves as what it leads to, wherever it leads

- **Status:** Accepted (owner 2027-01-01)
- **Date:** 2027-01-01

## Context

The local filesystem followed a symbolic link or junction only while its target stayed in the same root. On a machine
whose drives hold links to another drive or to a network share, fdash showed them as dead links that could not be
opened, while the file manager of the system opens them. What bounds fdash is what is mounted into its container and
the rights of its process; a link does not add to either.

## Decision

One rule on every system (Docker, server, desktop), with no exception, not for `/config` either: a link behaves as
what it leads to, wherever it leads.

- A link to a folder stands among the folders, opens and takes drops and pastes; the path stays the one through the
  link. A link to a file opens as the file. The target is told as a path of the storage where a root holds it, and its
  kind always.
- Delete, rename, move and undo act on the link. Nothing walks through a link: recursive delete, copy, size and
  search see a link. What a plugin writes stays confined to its declared output, with no link on the way.
- One file reached by two ways is one file: this goes by the identity of files and volumes, as does whether a move is
  a rename, and how much room a disk has.
- A write reached through a link into a folder of a root that is read-only is refused. A worker is told of all
  read-only roots for that. On Windows the disk of such a root is asked only when a link was followed.
- **Re-validation.** Within one job a folder path keeps leading to the same real folder as the first time the job went
  through it (the scan, before anything changes); otherwise the step fails (`IO_ERROR`, reason `changed`). "Inside the
  root" is no longer the test.
- **A copy of a folder** copies a link in it as a link that leads to the same place, also a broken one: relative when
  the new link and its target are in the same root, else absolute. Where no link can be made (Windows without the right
  to make them, a mounted archive) it is skipped with a warning. A junction is copied as a symbolic link.
- **A listing waits for no dead share.** On Windows the link says itself whether it is a folder (the directory
  attribute), so the listing never looks at a target. Therefore a link to nothing and a circle show there as what the
  link says it is, and opening it fails with an error. On Linux a look at the target is needed: one waits at most a
  second, after two that do not answer the listing asks no other, and a root has at most 16 looks that hang. What was
  not looked at shows as a plain link.

**Shortcuts of Windows (`.lnk`).** A shortcut to a folder that lies in the storage has the folder icon and stays a file
among the files; Enter, a double click or a tap goes to the real folder, and every other command treats it as the file
it is. The core reads the format itself (MS-SHLLINK, `fdash_domain::folder_shortcut`): the header's file attributes say
that it is a folder, `LinkInfo` gives the local path or the share, in UTF-16 where present, else in the system's code
page. No shell or COM call. Only the shortcut is read, never the target, so a shortcut to a folder that is gone still
looks like one and opening it says that the folder does not exist. A shortcut without a `LinkInfo` (only an item list,
environment variables or a relative path) stays a plain file. The same on every system; on Linux the paths are in no
root. A shortcut whose content is not on the disk (a
placeholder of a cloud client, the offline attribute) is not read and stays a plain file. At most 64 KiB of a shortcut are read, and a listing spends at most 1 s on them. The entry carries `shortcut`,
which plugin pages are not given.

## Alternatives considered

- **Keep the confinement and offer a setting to open links:** two behaviours to explain, and the safe one is not
  safer than the container's mounts.
- **Follow only where the target is in some root:** still dead links for the network share of the owner, and the rule
  would differ with the configuration.
- **Look at the targets on Windows too:** would tell a broken link apart there, at the price of a listing that waits for
  a share that does not answer. Looking only at targets on fixed local disks is possible later.
- **Skip links that leave the root when copying:** loses them silently in all but a warning; a link copied as a link
  keeps what the user had.

For shortcuts:

- **Ask the shell (COM) what a shortcut leads to:** may reach for the target, which hangs on a dead share, and only
  works on Windows.
- **Make a shortcut a link among the folders:** what copies and deletes it is right as the file it is; only opening it
  should differ.

## Consequences

Anyone who can create a link in a folder that fdash shows can point it at anything the process of fdash may read,
`/config` included; the mounts and the rights of the process are the limit. A link to a file that is in no root keeps
its own path when opened, and what saves through such a path refuses it as not a file. The permissions shown (may
write, may make links, name rules) are those of the link's own root.

Once users have rights to storages (ADR-0016), a link has to be judged by its real target, not by the root it stands
in. That is not built.
