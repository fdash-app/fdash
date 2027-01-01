# ADR-0066: A disk that is taken out has the id of its file system, and fdash looks for changes

- **Status:** Accepted (owner 2027-01-01)
- **Date:** 2027-01-01

## Context

Roots were found when they were asked for (ADR-0044, ADR-0064), so a plugged in stick appeared after a return to the
window or a reload. Its id was its drive letter, so a bookmark, location or tab on it belonged to whatever disk got
that letter next. On Linux everything was one root `filesystem`, without a way to tell a stick from the system disk.

## Decision

- **Removable disks** are USB sticks and disks and SD or MMC cards. Windows: a drive of the type "removable", or a
  fixed one whose bus is USB, SD or MMC (asked with a handle that has no access, which needs no administrator). Linux:
  the block device under `/sys` is `removable`, is an SD card or sits on a USB bus, itself or what it is made of (an
  encrypted stick).
- **The root id of a removable disk comes from the identity of its file system**: `usb-` and the volume serial number
  (Windows) or the UUID (Linux) in lower-case hex, without dashes, at most 28 digits. FAT has the same number on both.
  So every stored path belongs to that disk, without a field of its own. Disks that stay keep their id (`c`,
  `filesystem`). A disk that tells no identity keeps the id of its place (the letter, on Linux the name of its folder),
  as does the second of two with one identity (a stick and its clone): the one that had the identity keeps it.
- **What a person sees and types does not change.** `E:\Photos` is written and read as before: the letters of the
  paths follow the disks that are there, and a stick that was taken out keeps its letter while no other disk has it.
  Addresses have the id. The label on Windows is the letter, on Linux the volume name or the folder of the mount.
- **A stored path whose disk is not there** fails with `IO_ERROR` and the reason `rootMissing` ("not connected"), also
  for a disk that was not seen since the start. It never leads to another disk: a removable disk is asked for its
  number at every call (`otherDisk`), and a letter or folder that another disk now has is not reached under its old
  id. The same holds for a worker, and a job can be retried once the disk is back.
- **On Linux without the image, each mounted disk is a root beside `/`**: every mount of a block device (`/dev/…`, no
  loop or memory disk), but not the one `/` is on and nothing of the system (`/boot`, `/efi`, `/dev`, `/etc`, `/nix`,
  `/opt`, `/proc`, `/snap`, `/sys`, `/tmp`, `/usr`, `/var`, and `/run` but for `/run/media`). The deepest root holds a
  path. In the image nothing changes: its storage is what is mounted at the start.
- **fdash looks for changes about every 2 seconds**, only while a client listens for events and only where the storage
  is drives. The look uses what the system knows already: on Windows the mask of the drive letters, their types, the
  names of their volumes and, for drives of the type "removable", the count of media changes
  (`IOCTL_STORAGE_CHECK_VERIFY2`, which goes to the driver and may reach the disk, so a fixed disk on USB is not asked
  it: its volume name tells enough); on
  Linux `/proc/self/mountinfo`, `/sys` and `/dev/disk`. It wakes, waits for and opens no disk and asks no network
  drive anything. When it sees a change, the event `roots.changed` goes to every client, which reads `GET /roots`
  again and then reloads only the folders of the roots that came or went.
- **The start asks the removable disks**, before anything is served, since their ids are only known from them (and, on
  Linux, the disks mounted beside `/`, which no place tells of). All together have 1 s, as for a listing. No other
  drive is asked, so a network drive whose server is off delays no start (ADR-0044); with no such disk none is asked.
- **A job is for the disk it was made for** also on Linux, for a mounted disk whose id is the name of its folder: the
  job keeps the number of its device.
- `GET /roots` says the `kind` of a disk (`disk`, `removable`); folders of the storage and mounts have none.

## Alternatives considered

- **A field beside the letter in every stored path** (bookmarks, locations, tabs, history, jobs): changes many stored
  shapes for what the id does by itself.
- **A message of the system** (Windows: `WM_DEVICECHANGE`, which needs a window, or `CM_Register_Notification`, which
  needs none; Linux: waiting on `/proc/self/mountinfo`): differs on each system, and on Windows a changed card and the
  letter of a network drive would still need a look. A look every 2 seconds costs little and is the same everywhere.
  Messages can take its place behind the same port later ([later.md](../progress/later.md)).
- **Every disk with an id of its identity:** paths in addresses and logs would become unreadable for disks that never
  move.

## Consequences

- The number of a device on Linux may be another one after a restart: a job on a mounted disk without an identity is
  then refused and has to be made again.
- A stored path by the letter of a stick (`/e/…`, made before this) is not found any more.
- A stick that is formatted gets a new identity; what was stored for it does not lead to it.
- A locked BitLocker stick has no identity until it is unlocked, and is shown with its letter until the roots are read
  again.
- A cloned disk plugged in beside the original is shown with its letter.
- A file that is being read (a viewer, a download) or a running job holds a handle on its disk until it ends, which
  keeps the system from ejecting it. The look itself keeps none.
- The tests of the core use disks that are folders and invented mounts. Nothing here was tried with a real stick
  before it was written.
