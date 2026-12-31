/**
 * The bottom action bar of the single layout (brief 11.7 item 7, redesigned after MiXplorer, owner
 * decisions 2026-12-20). It holds command ids, resolved and run through the command registry like
 * keys and menus; this module decides which ids the bar shows as icons and which More lists: the
 * user's ordered list of the mode (`action-bar-order.ts`), split by the slots the bar has.
 */
import { ENABLED_MODULES } from "../modules/registry.ts";
import { type ActionBarMode, type ActionBarOrder, splitActionBar } from "./action-bar-order.ts";
import { type BarCategory, barCategories } from "./bar-categories.ts";
import type { CommandGroup } from "./command-group.ts";
import { partCommandIds } from "./menu-layout.ts";
import { isPluginCommandId } from "./plugin-command-id.ts";

/** Menus the bar opens: sorting, the selection's options and the rest of the list ("More"). */
export type ActionBarMenu = "sort" | "selection" | "more" | `group:${string}`;

export type ActionBarItem =
  | {
      readonly kind: "command";
      readonly commandId: string;
      readonly enabled: boolean;
      /** The command opens this menu; on the bar it drops down from the button. */
      readonly menu?: "sort";
    }
  | {
      readonly kind: "menu";
      readonly menu: "more";
      /** The menu's commands, in the order shown (those that can not run now too). */
      readonly commandIds: readonly string[];
    }
  /** A category with two or more commands, at the place of fdash's first command of it: opens their list. */
  | (BarCategory & { readonly kind: "group"; readonly enabled: boolean });

/** Commands of the "Sort" menu. */
export const SORT_COMMAND_IDS: readonly string[] = [
  "view.sortBy.name",
  "view.sortBy.ext",
  "view.sortBy.size",
  "view.sortBy.mtime",
];

/**
 * Commands of the selection menu (opened from the selected count). "Select by pattern" is not
 * listed: fdash has no such command yet.
 */
export const SELECTION_MENU_COMMAND_IDS: readonly string[] = ["selection.all", "selection.invert"];

/** Commands of the lists that open a menu instead of acting (`view.sortMenu`: Sort). */
export const MENU_OPENING_COMMANDS: Readonly<Record<string, "sort">> = { "view.sortMenu": "sort" };

export interface ActionBarInput {
  /** Whether the shown tab is in selection mode (a selection exists). */
  readonly selectionMode: boolean;
  /** Whether the clipboard offers a paste (Paste is in the list only then). */
  readonly canPaste: boolean;
  /** The user's lists, complete (`decodeActionBarOrder`). */
  readonly order: ActionBarOrder;
  /** Button slots of the bar in this mode, More included (measured by the bar). */
  readonly slots: number;
  /** Whether a command can run now. */
  readonly isEnabled: (commandId: string) => boolean;
  /** Whether there is such a command at all (`MenuState.has`). Absent: there is every one. */
  readonly has?: ((commandId: string) => boolean) | undefined;
  /** The group of a command's category, and the plugin commands menus list (`MenuState`). */
  readonly groupOf?: ((commandId: string) => CommandGroup | undefined) | undefined;
  readonly pluginCommandIds?: readonly string[] | undefined;
}

/** The menu a button of the bar opens, by its id (`menu:<menu>`, or a command's that opens one). */
export function barMenu(buttonId: string): ActionBarMenu | undefined {
  return buttonId.startsWith("menu:")
    ? (buttonId.slice("menu:".length) as ActionBarMenu)
    : MENU_OPENING_COMMANDS[buttonId];
}

/**
 * Commands listed (on the bar, in More and in the menus) only while they can run: the core's
 * Download, which applies to one file (owner decision 2026-12-21: Download of a folder or several
 * items comes from a module, hidden without a plugin that packs them, ADR-0033), moving a tab to a
 * window of its own (not on touch, ADR-0038), "Open with…" (a tab with a file), "Plugin
 * settings" (a tab that a plugin draws), "Reset the view" of a described screen, and module entries
 * marked `onlyWhenEnabled`.
 */
export const LISTED_ONLY_WHEN_ENABLED: ReadonlySet<string> = new Set([
  "entry.download",
  "tab.detach",
  "viewer.attach",
  "viewer.switch",
  "tab.pluginSettings",
  "tab.resetScreen",
  ...ENABLED_MODULES.actionBar
    .filter((entry) => entry.onlyWhenEnabled === true)
    .map((entry) => entry.commandId),
  ...ENABLED_MODULES.menus
    .filter((contribution) => contribution.onlyWhenEnabled === true)
    .flatMap((contribution) => partCommandIds(contribution.entry)),
]);

/** Whether an item of a list shows on the bar or in More now: Paste only while the clipboard offers it. */
export function shownOnBar(commandId: string, canPaste: boolean): boolean {
  return commandId !== "clipboard.paste" || canPaste;
}

/**
 * The list the bar shows in a mode: the user's order without what does not show now. A plugin
 * command the user put in the list shows only where it can run (owner 2026-12-21): hidden, like
 * in the menus (ADR-0025), where its `when` clause does not hold (Unpack on a text file) and while
 * its plugin is disabled or uninstalled (not registered); the items after it move up, as they do
 * for Paste without a draft, so the bar never holds a button that cannot apply. The same holds for
 * {@link LISTED_ONLY_WHEN_ENABLED}.
 */
function actionBarList(
  input: Pick<ActionBarInput, "selectionMode" | "canPaste" | "order" | "isEnabled" | "has">,
): {
  readonly mode: ActionBarMode;
  readonly ids: readonly string[];
} {
  const mode: ActionBarMode = input.selectionMode ? "selection" : "browsing";
  return {
    mode,
    ids: input.order[mode].filter(
      (id) =>
        shownOnBar(id, input.canPaste) &&
        input.has?.(id) !== false &&
        ((!isPluginCommandId(id) && !LISTED_ONLY_WHEN_ENABLED.has(id)) || input.isEnabled(id)),
    ),
  };
}

/**
 * The bar's icons, then More: the first items of the mode's list that fit (`slots` less the one
 * More keeps), the rest in More in list order, so nothing shows twice. Items that cannot run now
 * stay in place, disabled. In selection mode Done and the selected count come first (the app
 * draws them). A command of fdash whose category has more to offer stands for the category
 * (`barCategories`).
 */
export function actionBar(input: ActionBarInput): readonly ActionBarItem[] {
  const { mode, ids } = actionBarList(input);
  const { categories, absorbed } = barCategories(ids, input.order[mode], input);
  const { bar, more } = splitActionBar(
    ids.filter((id) => !absorbed.has(id)),
    input.slots,
  );
  const shown = bar.map((commandId): ActionBarItem => {
    const category = categories.get(commandId);
    if (category !== undefined) {
      return { kind: "group", ...category, enabled: category.commandIds.some(input.isEnabled) };
    }
    const menu = MENU_OPENING_COMMANDS[commandId];
    return {
      kind: "command",
      commandId,
      enabled: input.isEnabled(commandId),
      ...(menu === undefined ? {} : { menu }),
    };
  });
  return [...shown, { kind: "menu", menu: "more", commandIds: more }];
}
