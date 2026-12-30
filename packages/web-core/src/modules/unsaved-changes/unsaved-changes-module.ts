import type { CoreModule } from "../core-module.ts";
import { unsavedChangesCommands } from "./unsaved-changes-commands.ts";

/**
 * The list of unsaved changes as a module: an entry of the app menu before Settings, only while some
 * file has unsaved changes. No default keys.
 */
export const UNSAVED_CHANGES_MODULE: CoreModule = {
  id: "unsaved-changes",
  menus: [{ menu: "app", entry: "changes.unsaved", before: "settings.open", onlyWhenEnabled: true }],
  commands: unsavedChangesCommands,
};
