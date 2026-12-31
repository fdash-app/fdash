/**
 * The command of the module's menu entry: "Hide" in the menu of a location in the roots overview. Showing it
 * again and renaming are on the settings page.
 */
import type { VfsPathDto } from "@fdash-app/contracts";
import type { BrowseCommand, BrowseContext } from "../../commands/browse-context.ts";
import { cursorRow } from "../../commands/browse-context.ts";

/** What the command needs from the app's half of the module. */
export interface LocationControls {
  readonly hide: (path: VfsPathDto) => void;
}

/** The location under the cursor of the roots overview. */
function locationAt(context: BrowseContext): VfsPathDto | undefined {
  const row = cursorRow(context);
  return row?.kind === "root" ? row.path : undefined;
}

export function locationCommands(controls: LocationControls): readonly BrowseCommand[] {
  return [
    {
      id: "locationChoice.hide",
      titleKey: "commands.locationChoice.hide",
      icon: "remove",
      isEnabled: (context) => locationAt(context) !== undefined,
      run: (context) => {
        const path = locationAt(context);
        if (path !== undefined) controls.hide(path);
      },
    },
  ];
}
