import type { CoreModule } from "../core-module.ts";
import { bookmarkCommands } from "./bookmark-commands.ts";

/**
 * Bookmarks as a module (ADR-0031): Ctrl+D opens the hotlist; "Bookmark this folder" and "Remove
 * bookmark" stand before "Set as home" in the tab menu, only the one that applies listed,
 * and only on a tab that shows a folder.
 */
export const BOOKMARKS_MODULE: CoreModule = {
  id: "bookmarks",
  keymap: { "bookmarks.hotlist": ["Ctrl+D"] },
  menus: [
    { menu: "tab", entry: "bookmark.add", before: "tab.setHome", onlyWhenEnabled: true, onlyOnFolder: true },
    {
      menu: "tab",
      entry: "bookmark.remove",
      after: "bookmark.add",
      onlyWhenEnabled: true,
      onlyOnFolder: true,
    },
  ],
  commands: bookmarkCommands,
};
