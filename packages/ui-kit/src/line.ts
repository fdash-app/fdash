/**
 * A line of fdash's frame: 1 unit high (`--fd-unit`) with its dividing line inside, so its controls are as high as what
 * the line leaves them, not as in a bar. The path row, the header of a tab, the function keys and a list's column header.
 */
export const LINE = "h-unit [--fd-control-height:var(--fd-line-control-height)]";

/**
 * Fields in a line. A field is as high as a button there, though a line of its text wants more. A native drop-down list cuts the letters that
 * go below the line at that height, whatever its line height is, so with a mouse it is the kind that centres them, or has smaller letters
 * where the browser does not know that kind.
 */
export const FIELDS_IN_LINE =
  "[&_:is(input,select)]:h-control [&_:is(input,select)]:leading-(--fd-tool-text-height) fine:[&_select]:[appearance:base-select] fine:not-supports-[appearance:base-select]:[&_select]:text-sm";
