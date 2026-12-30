/** "Unsaved changes": the list of the files that have any, offered only while there are some. */
import type { BrowseContext } from "../../commands/browse-context.ts";
import type { Command } from "../../commands/command-registry.ts";

/** What the command needs from the app's half of the module. */
export interface UnsavedChangesControls {
  /** How many files have unsaved changes now. */
  readonly count: () => number;
  /** Shows their list. */
  readonly show: () => void;
}

/** The module's command (`commands` of `UNSAVED_CHANGES_MODULE`). */
export function unsavedChangesCommands(controls: UnsavedChangesControls): readonly Command<BrowseContext>[] {
  return [
    {
      id: "changes.unsaved",
      titleKey: "commands.changes.unsaved",
      icon: "editFile",
      isEnabled: () => controls.count() > 0,
      run: () => controls.show(),
    },
  ];
}
