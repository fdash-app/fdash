# Listings of folders (ADR-0057)

Part of the [architecture overview](../architecture.md).

The app shows a folder from `GET /fs/list/parts`: the entries come in parts while the core reads them. `GET /fs/list`
answers the same entries as one JSON text, with `filter`, `limit` and `cursor`. It stays for plugin pages, the filter
of a folder that still loads, and small callers.

- **The answer** is JSON lines (`contracts/src/http/listing-parts.ts`): `start` with the folder's path, `part` with the
  columns of up to 4,096 entries (a mount: the page of its provider), then `end` or `error`. What few entries have
  (hidden, link target, number of children, a shown name that differs) names its entry by number. A failure before the
  first part is a normal error body. An answer without a last line was cut off and never counts as the folder.
- **Reading** (`local_vfs/listing.rs`): all names are read and sorted first, then each part is looked up when the
  transport asks for it. Between two parts a listing holds the folder open and the names, but no thread for files
  (`pooled_vfs.rs`), so a slow phone holds nobody up. Dropping the answer stops it. A listing whose next part nobody
  takes for 45 s is closed and fails with `CANCELLED` (`pooled_listing.rs`): Windows renames no folder above an open one. The JSON answer joins the same parts.
  An item that goes away meanwhile is left out.
- **Links** (ADR-0065). A link says the `kind` it leads to, wherever that is, and its `target` where a root holds it
  (`vfs/storage_places.rs`, by the text of the path). On Windows the link itself says whether it is a folder and no
  target is touched; so a link to nothing and a circle show as what the link says, and opening them fails. On Linux the
  targets of a part are looked at after its entries, by a thread of their own (`local_vfs/link_targets.rs`): one look
  waits at most 1 s, after 2 without an answer the listing asks no other, and a root has at most 16 that hang; a link
  that was not looked at has no `kind`. web-core `listing/listing-view.ts` alone says how a row behaves
  (`leadsToFolder`, `leadsToFile`, `actsAs`); what changes or removes files takes the row's own kind. Plugin pages are
  not told the kind. Through a link, as anywhere, folders are not watched (OQ-17): a listing is read again after every
  finished job, on reconnect and when the window gets focus.
- **Shortcuts** (ADR-0065). For a file named `*.lnk` of at most 1 MiB the first 64 KiB are read and parsed
  (`local_vfs/shortcuts.rs`, domain `shell_link.rs`); `shortcut` is the folder of the storage it names, by the text
  alone. On Windows one that a cloud client keeps elsewhere (attributes offline or recall) is not read, which
  would fetch it. One listing spends at most 1 s on it; what it did not reach are plain files. Measured on an NVMe disk of
  Windows, release build: 10,000 shortcuts add about 0.27 s to the 25 ms of their listing. A read
  that does not answer is bounded only by the system, like the calls of the listing itself, and holds one of the 16
  file threads of its root until then.
- **Hidden.** The system's part of `fdash-os` says it in `ItemLook` (Windows: the hidden attribute, read with the rest
  of the look; Linux: a name that starts with a dot); `LocalVfs` passes it on and adds fdash's own temporary names
  (domain `is_own_temporary_name`). Nothing marks those on disk: the mark would stay on the final file. Mounts have no
  hidden entries, so that "Select all" and a copy leave nothing out of an archive unseen.
- **Ports.** `BlockingVfs::open_listing` gives a `ListingReader`, `VfsProvider::list_in_parts` a stream of entries; both
  have defaults that follow the pages of `list`, which mounts use.
- **Numbers of children** share 1.5 s over the whole listing. Counting ends with the part that brings the listing over
  2,000 folders; the parts before keep their numbers.
- **Unchanged.** `end` carries a tag: a digest of the parts, and one of the numbers of children. When a folder has no number
  (the time ran out, it cannot be read, there are too many), only the first counts, or a slow disk would send everything
  at each return. A folder with other items has another time, too; on a file system that does not keep that time (FAT), its number
  may then stay old until the listing changes. With `known=<tag>` the core reads the folder, and answers
  `same` when the tag is still right; else it sends the whole listing. So coming back to the window costs the reading,
  but no transfer, no check and no drawing.
- **Compression** (`fdash-server` `http/gzip.rs`): JSON and JSON lines go out in gzip, level 1, when the client takes it.
  Each part is flushed, so it arrives as soon as before. Whatever announces its length is a file and stays as it is,
  except those of the web app and of [plugin pages](plugin-pages.md). The desktop link is never compressed.
- **The client.** `CoreClient.readListing` checks each line; the desktop app reads it over the `fdash:` scheme.
  `features/panel/listing-queries.ts` joins the rows (`web-core` `partRows`) and shows them when the last part is there, so rows
  never jump; until then the status line counts. The query keeps rows, not DTOs. A row makes its path when asked for it.
