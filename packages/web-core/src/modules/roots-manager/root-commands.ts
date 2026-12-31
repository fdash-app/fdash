/**
 * The command of the roots manager's menu entry: "Hide" in the menu of a root in the roots overview. Showing it
 * again and renaming are on the settings page.
 */
import type { BrowseCommand, BrowseContext } from "../../commands/browse-context.ts";
import { cursorRow } from "../../commands/browse-context.ts";

/** What the command needs from the app's half of the module. */
export interface RootControls {
  readonly hide: (rootId: string) => void;
}

/** The id of the root under the cursor of the roots overview. */
function rootAt(context: BrowseContext): string | undefined {
  const row = cursorRow(context);
  return row?.kind === "root" ? row.path.rootId : undefined;
}

export function rootCommands(controls: RootControls): readonly BrowseCommand[] {
  return [
    {
      id: "rootChoice.hide",
      titleKey: "commands.rootChoice.hide",
      icon: "remove",
      isEnabled: (context) => rootAt(context) !== undefined,
      run: (context) => {
        const rootId = rootAt(context);
        if (rootId !== undefined) controls.hide(rootId);
      },
    },
  ];
}
