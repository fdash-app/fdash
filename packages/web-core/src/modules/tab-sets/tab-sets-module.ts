import type { CoreModule } from "../core-module.ts";
import { tabSetCommands } from "./tab-set-commands.ts";

/**
 * Tab sets as a module (ADR-0031): the submenu "Tab sets" ends the tab menu, with saving the tabs as
 * a set and opening one (the menu of the saved sets, owner decision 2026-12-22).
 */
export const TAB_SETS_MODULE: CoreModule = {
  id: "tab-sets",
  menus: [
    {
      menu: "tab",
      after: "tab.setHome",
      entry: {
        id: "tabSets",
        titleKey: "tabSets.menu",
        icon: "saveTabSet",
        items: [
          { commandId: "tabSet.save", titleKey: "tabSets.inMenu.save" },
          { commandId: "tabSet.choose", titleKey: "tabSets.inMenu.open" },
        ],
      },
    },
  ],
  commands: tabSetCommands,
};
