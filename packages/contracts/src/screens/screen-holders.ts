import type { ScreenElementType } from "./screen-elements.ts";

/*
 * What may stand in the parts that do not take everything. Both SDKs offer exactly this, and every user interface draws all of it;
 * anywhere else any element may stand but a separator, which means something only in a menu.
 */

export const SCREEN_LINE_PARTS = [
  "button",
  "image",
  "link",
  "menu",
  "progress",
  "spacer",
  "text",
  "textPlace",
] as const satisfies readonly ScreenElementType[];

export const SCREEN_BAR_PARTS = [
  "button",
  "checkbox",
  "filter",
  "image",
  "link",
  "menu",
  "progress",
  "select",
  "spacer",
  "text",
  "textField",
  "textPlace",
] as const satisfies readonly ScreenElementType[];

export const SCREEN_MENU_PARTS = [
  "button",
  "checkbox",
  "filter",
  "link",
  "select",
  "separator",
] as const satisfies readonly ScreenElementType[];
