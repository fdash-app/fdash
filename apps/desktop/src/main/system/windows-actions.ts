import type { ElectronShell, SystemActions } from "./system-actions.ts";

/** Windows: the shell does everything, programs and scripts too, and asks itself for a program. */
export function windowsActions(shell: ElectronShell): SystemActions {
  return {
    async open(item) {
      // A text that says what failed, empty when nothing did.
      return (await shell.openPath(item.osPath)) === "" ? undefined : "refused";
    },
    async reveal(item) {
      shell.showItemInFolder(item.osPath);
      return undefined;
    },
  };
}
