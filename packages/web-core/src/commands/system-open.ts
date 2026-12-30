/**
 * Files in the system's programs (desktop app, ADR-0062): when Enter gives a file to the system, and
 * the commands "Open in the default program" and "Show in Explorer". Only the user runs them, by a
 * key, a click or a menu of the app's own page.
 */
import type { VfsPathDto } from "@fdash-app/contracts";
import { leadsToFile, type Row } from "../listing/listing-view.ts";
import { type BrowseCommand, type BrowseContext, cursorRow, listsFolder } from "./browse-context.ts";
import type { PlatformInfo } from "./platform-info.ts";

/** Whether the system can open this file: the app can ask it, and the file is not inside an archive. */
export function opensWithSystem(platform: PlatformInfo | undefined, path: VfsPathDto): boolean {
  return platform?.capabilities.openWithSystem === true && path.mount === undefined;
}

/** The file under the cursor, when the system can open it; of several marked ones only this one. */
export function systemFile(context: BrowseContext): Row | undefined {
  const row = cursorRow(context);
  if (row === undefined || !leadsToFile(row)) return undefined;
  return opensWithSystem(context.platform, row.path) ? row : undefined;
}

/** The item under the cursor, when the file manager can show it: a link as itself. */
function shown(context: BrowseContext): Row | undefined {
  const row = cursorRow(context);
  if (row === undefined || row.kind === "parent" || !listsFolder(context)) return undefined;
  return row.path.mount === undefined ? row : undefined;
}

export const SYSTEM_COMMANDS: readonly BrowseCommand[] = [
  {
    id: "entry.openWithSystem",
    titleKey: "commands.entry.openWithSystem",
    icon: "openWithSystem",
    runsOnHeldKey: false,
    isOffered: ({ platform }) => platform?.capabilities.openWithSystem === true,
    isEnabled: (context) => systemFile(context) !== undefined,
    run: (context) => {
      const row = systemFile(context);
      if (row !== undefined) context.openItem?.(row, "open");
    },
  },
  {
    id: "entry.revealInOs",
    titleKey: "commands.entry.revealInOs",
    icon: "reveal",
    runsOnHeldKey: false,
    isOffered: ({ platform }) => platform?.capabilities.revealInOs === true,
    isEnabled: (context) => shown(context) !== undefined,
    run: (context) => {
      const row = shown(context);
      if (row !== undefined) context.openItem?.(row, "reveal");
    },
  },
];
