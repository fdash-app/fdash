/** Editing entry names reversibly. */
export { type EditableName, editableName, parseEditedName, sameSegment } from "./edited-name.ts";
export { checkInlineRename, type InlineRenameCheck } from "./inline-rename-check.ts";
export { baseNameRange, type TextRange, toggledNameRange, wholeRange } from "./name-range.ts";
export { checkNewName, type NewNameCheck } from "./new-name-check.ts";
