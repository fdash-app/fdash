import type { ScreenIcon } from "@fdash-app/contracts";
import type { IconName } from "@fdash-app/ui-kit";

const ICONS: Readonly<Record<ScreenIcon, IconName>> = {
  search: "search",
  goTo: "goTo",
  previous: "previousTab",
  next: "nextTab",
  add: "add",
  edit: "edit",
  delete: "delete",
  save: "save",
  refresh: "refresh",
  undo: "undo",
  redo: "redo",
  copy: "copy",
  download: "download",
  settings: "settings",
  info: "info",
};

/** The sign for what a plugin says of a button; for one that this fdash does not know the sign of any plugin. */
export const iconOf = (icon: ScreenIcon): IconName => ICONS[icon] ?? "plugin";
