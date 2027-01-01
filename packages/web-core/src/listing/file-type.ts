/**
 * The generic icon of a row (brief 11.7 item 11, OQ-7): what the core itself knows about an item,
 * its kind. Formats (audio, images, archives) are file types that plugins declare, the built-in
 * "File types" plugin among them (`plugins/file-types.ts`); a file no enabled plugin names keeps
 * the generic file icon. Pure, so the icon is the same everywhere.
 */
import { placeIcon } from "../roots/app-root.ts";
import { actsAs, type Row } from "./listing-view.ts";

export type EntryIcon = "root" | "removable" | "parent" | "folder" | "symlink" | "file" | "other";

/** The generic icon of a row, a link as what it leads to and a shortcut to a folder as a folder. A place of the roots overview has its own. */
export function rowEntryIcon(row: Row): EntryIcon {
  if (row.kind === "root") return placeIcon(row);
  return row.shortcut !== undefined ? "folder" : entryIcon(actsAs(row));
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
