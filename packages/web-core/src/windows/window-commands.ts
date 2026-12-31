import type { Command } from "../commands/command-registry.ts";
import type { MenuState } from "../commands/menus.ts";

/** What the commands of a window with one tab act on. */
export interface DetachedWindowContext {
  /** Gives the tab back to the app's window. */
  readonly attach: () => void;
  readonly close: () => void;
}

/** What the menus know of a window with one tab: it lists no files and has no action bar. */
export const DETACHED_MENU_STATE: Pick<
  MenuState,
  "selectionMode" | "selectionCount" | "showsFolder" | "canPaste" | "actionBar"
> = {
  selectionMode: false,
  selectionCount: 0,
  showsFolder: false,
  canPaste: false,
  actionBar: { order: { browsing: [], selection: [] }, slots: { browsing: 0, selection: 0 } },
};

/**
 * The commands of a window with one tab.
 */
export const DETACHED_WINDOW_COMMANDS: readonly Command<DetachedWindowContext>[] = [
  {
    id: "viewer.attach",
    titleKey: "commands.viewer.attach",
    icon: "attachTab",
    run: ({ attach }) => attach(),
  },
  {
    id: "viewer.back",
    titleKey: "commands.viewer.back",
    icon: "back",
    // Its list is in the other window. Known here, so the key is not left to the browser (F3 searches there).
    run: () => undefined,
  },
  { id: "viewer.close", titleKey: "commands.viewer.close", icon: "dismiss", run: ({ close }) => close() },
  { id: "tab.close", titleKey: "commands.tab.close", icon: "closeTab", run: ({ close }) => close() },
];
