import type { PathSegmentDto } from "@fdash-app/contracts";
import { parseEditedName, sameSegment } from "./edited-name.ts";

export type NewNameCheck =
  | { readonly kind: "invalid" }
  | { readonly kind: "exists" }
  | { readonly kind: "name"; readonly name: PathSegmentDto };

/**
 * Checks `text` as the name of an entry that is not there yet, against the names that are (`siblings`): the name of
 * a new folder, of a renamed entry and of a plugin's form field `format: entryName`.
 */
export function checkNewName(text: string, siblings: readonly PathSegmentDto[]): NewNameCheck {
  const name = parseEditedName(text, false);
  if (name === null) return { kind: "invalid" };
  if (siblings.some((sibling) => sameSegment(sibling, name))) return { kind: "exists" };
  return { kind: "name", name };
}
