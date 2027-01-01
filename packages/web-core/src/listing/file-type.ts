/**
 * The generic icon of a row (brief 11.7 item 11, OQ-7): what the core itself knows about an item,
 * its kind. Formats (audio, images, archives) are file types that plugins declare, the built-in
 * "File types" plugin among them (`plugins/file-types.ts`); a file no enabled plugin names keeps
 * the generic file icon. Pure, so the icon is the same everywhere.
 */
import { isRootPath } from "../roots/app-root.ts";
import { actsAs, type Row } from "./listing-view.ts";

export type EntryIcon = "root" | "parent" | "folder" | "symlink" | "file" | "other";

/** The generic icon of a row, a link as what it leads to and a shortcut to a folder as a folder. A location that is a folder in a storage looks like one. */
export function rowEntryIcon(row: Row): EntryIcon {
  const isFolder = row.shortcut !== undefined || (row.kind === "root" && !isRootPath(row.path));
  return isFolder ? "folder" : entryIcon(actsAs(row));
}

/** The generic icon of a kind of row. */
export function entryIcon(kind: Row["kind"]): EntryIcon {
  switch (kind) {
    case "root":
      return "root";
    case "parent":
      return "parent";
    case "directory":
      return "folder";
    case "symlink":
      return "symlink";
    case "other":
      return "other";
    case "file":
      return "file";
  }
}
