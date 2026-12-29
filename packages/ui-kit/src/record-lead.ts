import type { PictureShape } from "./picture.tsx";
import type { RecordRow } from "./record-types.ts";

/** Deeper rows of a tree begin where these do, or their names had no room; a screen reader says how deep they are. */
const DEEPEST_INDENT = 8;

/** The indent before the value in the first column of a `RecordTable`, in icons. */
export const indentOf = ({ level = 0 }: Pick<RecordRow, "level">): number => Math.min(level, DEEPEST_INDENT);

/** How many times its height a picture there is wide. */
export const PICTURE_ASPECT: Readonly<Record<PictureShape, number>> = {
  portrait: 2 / 3,
  square: 1,
  landscape: 16 / 9,
};
