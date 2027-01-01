import type { Row } from "@fdash-app/web-core";

/** The translated texts a row needs besides its formatted values. */
export interface RowTexts {
  readonly readOnly: string;
  /** Said of a disk that is taken out, which only its icon shows. */
  readonly removable: string;
  readonly parent: string;
  /** A link's description: what it leads to, or that it is a link when that is not known. */
  readonly link: (to: "file" | "directory" | "other" | undefined) => string;
  readonly hidden: string;
  /** The description of a shortcut to a folder. */
  readonly shortcut: string;
  /** A folder's description: "Folder", or "Folder, 3 items" when its child count is known. */
  readonly folder: (count: number | undefined, formatted: string) => string;
}

/**
 * A row's accessible description (m6-accessibility item 11): what the row shows besides its
 * name, read after it: read-only, hidden, "Folder, N items", the size and the date.
 */
export function rowDescription(
  row: Row,
  cells: { readonly size: string; readonly modified: string; readonly count: string },
  texts: RowTexts,
): string {
  const folder = row.kind === "directory" ? texts.folder(row.childCount, cells.count) : "";
  const link = row.kind === "symlink" ? texts.link(row.link?.kind) : "";
  const shortcut = row.shortcut === undefined ? "" : texts.shortcut;
  const disk = row.removable === true ? texts.removable : "";
  const state = [disk, row.readOnly ? texts.readOnly : "", row.isHidden ? texts.hidden : ""];
  const parts = [...state, link, shortcut, folder, cells.size, cells.modified];
  return parts.filter((part) => part !== "").join(", ");
}
