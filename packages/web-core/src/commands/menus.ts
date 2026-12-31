/**
 * Which commands the action bar and the shell's menus list (brief 11.7 items 7 and 9). The app
 * shows them and runs the chosen id through the command registry; what is listed is decided here.
 */

import { ENABLED_MODULES } from "../modules/registry.ts";
import {
  type ActionBarItem,
  type ActionBarMenu,
  actionBar,
  LISTED_ONLY_WHEN_ENABLED,
  SELECTION_MENU_COMMAND_IDS,
  SORT_COMMAND_IDS,
} from "./action-bar.ts";
import type { ActionBarMode, ActionBarOrder } from "./action-bar-order.ts";
import type { BarCategory } from "./bar-categories.ts";
import type { CommandGroup } from "./command-group.ts";
import { type CommandLook, shortLook } from "./command-look.ts";
import { groupEntries } from "./group-entries.ts";
import {
  listedLayout,
  type MenuLayout,
  partCommandIds,
  type TitledCommand,
  withPart,
} from "./menu-layout.ts";
import { isPluginCommandId } from "./plugin-command-id.ts";
import { PATH_MENU_COMMAND_IDS, TAB_MENU } from "./tab-commands.ts";

/**
 * The file context menu (right button held, Shift+F10, the ContextMenu key; owner decision
 * 2026-12-20): what can be done with the cursor row or the selection, and in the folder.
 */
export const FILE_MENU_COMMAND_IDS: readonly string[] = [
  "entry.open",
  "entry.view",
  "entry.edit",
  "entry.openWith",
  "entry.openWithSystem",
  "entry.revealInOs",
  "entry.openInNewTab",
  "entry.download",
  "clipboard.copy",
  "clipboard.cut",
  "clipboard.paste",
  "entry.rename",
  "entry.delete",
  "folder.create",
  "selection.info",
];

/**
 * The app menu, opened from the logo at the start of the header (owner decision 2026-12-21): what
 * the header offered before the tabs moved into it, and About at its end (owner decision 2026-12-21).
 */
export const APP_MENU_COMMAND_IDS: readonly string[] = ["file.upload", "settings.open", "app.about"];

/**
 * A menu of commands: the file and tab context menus, the path bar menu, the app menu and the
 * action bar's menus.
 */
export type CommandMenuKind = "file" | "tab" | "path" | "app" | ActionBarMenu;

export interface MenuState {
  /** Whether the shown tab is in selection mode, and how many items are selected. */
  readonly selectionMode: boolean;
  readonly selectionCount: number;
  /**
   * Whether the shown tab shows a folder or the roots, and not a file or a plugin's page: only then the
   * menus list what is about that folder (`LISTED_ONLY_ON_A_FOLDER`).
   */
  readonly showsFolder: boolean;
  /** Whether the clipboard offers a paste. */
  readonly canPaste: boolean;
  /** The user's action bar lists and the bar's button slots per mode (More's content follows them). */
  readonly actionBar: {
    readonly order: ActionBarOrder;
    readonly slots: Readonly<Record<ActionBarMode, number>>;
  };
  /**
   * Whether there is such a command at all, in this window and now (`Command.isOffered`); one there is not is not
   * listed. Absent: there is every one.
   */
  readonly has?: (commandId: string) => boolean;
  /** Whether a command can run now (the command registry). */
  readonly isEnabled: (commandId: string) => boolean;
  /**
   * A command's title and icon now (`commandLook` with the state's when-clause lookup): variants
   * applied, a plugin's own icon and badge.
   */
  readonly lookOf: (commandId: string) => CommandLook;
  /**
   * Plugin commands placed in menus of file actions (`pluginMenuCommandIds`): listed after the
   * core's commands in the file context menu and in More while they are enabled; More leaves out
   * those the user put in the mode's action bar list (they show at their place there).
   */
  readonly pluginCommandIds?: readonly string[];
  /** The group whose submenu lists a plugin command (`Command.group`); none: flat. */
  readonly groupOf?: (commandId: string) => CommandGroup | undefined;
  /** The title a look shows (translated), for sorting the plugins' entries; default its own text or key. */
  readonly titleOf?: (look: CommandLook) => string;
  /** What waits behind a command (`Command.attention`): an i18next key, or `undefined`. */
  readonly attentionOf?: (commandId: string) => string | undefined;
}

/**
 * Commands a menu lists only on a tab that shows a folder (owner decision 2026-12-28): "Set as home" and
 * module entries marked `onlyOnFolder`. They still run elsewhere, for the folder the tab belongs to.
 */
const LISTED_ONLY_ON_A_FOLDER: ReadonlySet<string> = new Set([
  "tab.setHome",
  ...ENABLED_MODULES.menus
    .filter((contribution) => contribution.onlyOnFolder === true)
    .flatMap((contribution) => partCommandIds(contribution.entry)),
]);

/** The action bar's items: the icons that fit, then More with the rest of the mode's list. */
export function actionBarItems(state: MenuState): readonly ActionBarItem[] {
  return actionBar({
    selectionMode: state.selectionMode,
    canPaste: state.canPaste,
    order: state.actionBar.order,
    slots: state.actionBar.slots[state.selectionMode ? "selection" : "browsing"],
    isEnabled: state.isEnabled,
    groupOf: state.groupOf,
    pluginCommandIds: state.pluginCommandIds,
    has: state.has,
  });
}

/** The category a menu of the action bar lists (`group:<id>`), while the bar still holds it. */
export function barCategory(menu: CommandMenuKind, state: MenuState): BarCategory | undefined {
  if (!menu.startsWith("group:")) return undefined;
  return actionBarItems(state).find((item) => item.kind === "group" && `group:${item.group.id}` === menu) as
    | BarCategory
    | undefined;
}

/** The menus whose commands do not depend on the action bar. */
type FixedMenu = Exclude<CommandMenuKind, "more" | `group:${string}`>;

/** A core menu with the entries the enabled modules add to it, each beside the command it names. */
function withModuleMenuEntries(menu: FixedMenu, core: MenuLayout): MenuLayout {
  return ENABLED_MODULES.menus
    .filter((entry) => entry.menu === menu)
    .reduce((layout, contribution) => withPart(layout, contribution.entry, contribution), core);
}

const FIXED_MENUS: Readonly<Record<FixedMenu, MenuLayout>> = {
  file: withModuleMenuEntries("file", [FILE_MENU_COMMAND_IDS]),
  tab: withModuleMenuEntries("tab", TAB_MENU),
  path: withModuleMenuEntries("path", [PATH_MENU_COMMAND_IDS]),
  app: withModuleMenuEntries("app", [APP_MENU_COMMAND_IDS]),
  sort: withModuleMenuEntries("sort", [SORT_COMMAND_IDS]),
  selection: withModuleMenuEntries("selection", [SELECTION_MENU_COMMAND_IDS]),
};

/**
 * The commands a menu lists, in order: the core's with the modules' entries, then the plugins'
 * (`pluginCommandIds`). A module entry marked `onlyWhenEnabled` is listed only where it can run
 * (of a module's "Bookmark this folder" and "Remove bookmark" only the one that applies), and so
 * is the core's Download (`LISTED_ONLY_WHEN_ENABLED`); a plugin
 * command only where it can run (its `when` clause holds, ADR-0025: an Unpack on a text file is
 * hidden, not shown disabled); other commands are listed even when they cannot run now (shown
 * disabled).
 */
export function menuCommandIds(menu: CommandMenuKind, state: MenuState): readonly string[] {
  if (menu.startsWith("group:")) return barCategory(menu, state)?.commandIds ?? [];
  const { core, plugins } = menuParts(menu as PlainMenu, state);
  return [...core.flat().flatMap(partCommandIds), ...plugins];
}

/**
 * What waits behind a menu's commands (the first one's `attention`, an i18next key): the button
 * that opens the menu shows a dot too (brief 11.11: the logo, for Settings in the app menu).
 */
export function menuAttention(menu: CommandMenuKind, state: MenuState): string | undefined {
  const { attentionOf } = state;
  if (attentionOf === undefined) return undefined;
  return menuCommandIds(menu, state)
    .map((commandId) => attentionOf(commandId))
    .find((attention) => attention !== undefined);
}

/** A menu that lists commands in groups; the other kind is the list of one category. */
type PlainMenu = FixedMenu | "more";

function menuParts(
  menu: PlainMenu,
  state: MenuState,
): { readonly core: MenuLayout; readonly plugins: readonly string[] } {
  const inBarList = state.actionBar.order[state.selectionMode ? "selection" : "browsing"];
  // What a category button of the bar holds is in that button's list, not in More a second time.
  const onBar = new Set(
    menu === "more"
      ? actionBarItems(state).flatMap((item) => (item.kind === "group" ? item.commandIds : []))
      : [],
  );
  const plugins =
    menu === "file" || menu === "more"
      ? (state.pluginCommandIds ?? []).filter(
          (id) => state.isEnabled(id) && !(menu === "more" && (inBarList.includes(id) || onBar.has(id))),
        )
      : [];
  const layout: MenuLayout =
    menu === "more"
      ? [
          actionBarItems(state).flatMap((item) =>
            item.kind === "menu" && item.menu === "more" ? item.commandIds : [],
          ),
        ]
      : FIXED_MENUS[menu];
  const isListed = (id: string) =>
    state.has?.(id) !== false &&
    (!LISTED_ONLY_WHEN_ENABLED.has(id) || state.isEnabled(id)) &&
    (!LISTED_ONLY_ON_A_FOLDER.has(id) || state.showsFolder);
  return { core: listedLayout(layout, isListed), plugins };
}

/** One command of a menu: whether it can run now and its first key chord (the hint shown). */
export interface MenuCommandEntry {
  readonly kind: "command";
  readonly commandId: string;
  /** The command's title and icon now; the icon is drawn before the title. */
  readonly look: CommandLook;
  readonly enabled: boolean;
  readonly shortcut: string | null;
  /** A separator line goes before it: a group of the menu starts here, or the plugins' entries. */
  readonly separatorBefore?: true;
  /** What waits behind it (`Command.attention`), as an i18next key; its item shows a dot. */
  readonly attention?: string;
}

/**
 * A submenu, of the menu's own (`MenuSubmenu`) or of a category of plugin commands (owner decision
 * 2026-12-21): its title and icon, and the commands it lists (each with its own shortcut hint).
 */
export interface MenuSubmenuEntry {
  readonly kind: "submenu";
  /** The id of the submenu or the category. */
  readonly id: string;
  readonly look: CommandLook;
  readonly children: readonly MenuCommandEntry[];
  readonly separatorBefore?: true;
}

/** One item of a menu: a command, or a submenu of commands. */
export type MenuEntry = MenuCommandEntry | MenuSubmenuEntry;

/**
 * The items a menu shows: the core's (`menuCommandIds`), a separator between its groups and its
 * submenus with the short titles of their commands, then, after a separator, the plugins' entries,
 * sorted by title, a category with two or more commands as a submenu (`groupEntries`; modules make
 * the groups). A category that a command of the core's part names stands at that command's place,
 * with the plugins' commands of it. The list of one category (`group:<id>`) is that submenu's. Each command with whether it can run now and the shortcut hint from the keymap
 * (`chordsOf`, the first chord bound to the command).
 */
export function menuEntries(
  menu: CommandMenuKind,
  state: MenuState,
  chordsOf: (commandId: string) => readonly string[],
): readonly MenuEntry[] {
  const entry = (commandId: string): MenuCommandEntry => {
    const attention = state.attentionOf?.(commandId);
    return {
      kind: "command",
      commandId,
      look: state.lookOf(commandId),
      enabled: state.isEnabled(commandId),
      shortcut: chordsOf(commandId)[0] ?? null,
      ...(attention === undefined ? {} : { attention }),
    };
  };
  const titleOf = state.titleOf ?? ((look: CommandLook) => look.title ?? look.titleKey);
  const grouped = (commandIds: readonly string[]) =>
    groupEntries(
      commandIds.map((commandId) => ({ ...entry(commandId), group: state.groupOf?.(commandId) })),
      titleOf,
    );
  const inSubmenu = (item: MenuCommandEntry): MenuCommandEntry => ({
    ...withoutGroup(item),
    look: shortLook(item.look),
  });
  if (menu.startsWith("group:")) {
    return grouped(menuCommandIds(menu, state)).flatMap((part) =>
      part.kind === "item" ? [withoutGroup(part.item)] : part.items.map(inSubmenu),
    );
  }
  const { core, plugins } = menuParts(menu as PlainMenu, state);
  // The core's commands that name a category; a plugin's command in More's list is where the user put it.
  const named = core
    .flat()
    .filter((part) => typeof part === "string")
    .filter((id) => !isPluginCommandId(id) && state.groupOf?.(id) !== undefined);
  /** What stands at the place of a core command of a category: the submenu, or nothing for a further one. */
  const atCorePlace = new Map<string, readonly MenuEntry[]>();
  const others: MenuEntry[] = [];
  for (const part of grouped([...named, ...plugins])) {
    if (part.kind === "item") {
      if (!named.includes(part.item.commandId)) others.push(withoutGroup(part.item));
      continue;
    }
    const submenu: MenuEntry = {
      kind: "submenu",
      id: part.group.id,
      look: part.group.look,
      children: part.items.map(inSubmenu),
    };
    const [first, ...further] = named.filter((id) => part.items.some((item) => item.commandId === id));
    if (first === undefined) others.push(submenu);
    else atCorePlace.set(first, [submenu]);
    for (const id of further) atCorePlace.set(id, []);
  }
  const titled = ({ commandId, titleKey }: TitledCommand): MenuCommandEntry => {
    const command = entry(commandId);
    return inSubmenu({ ...command, look: { ...command.look, short: { titleKey } } });
  };
  const own = core.map((group) =>
    group.flatMap((part): readonly MenuEntry[] => {
      if (typeof part === "string") return atCorePlace.get(part) ?? [entry(part)];
      if (!("items" in part)) return [titled(part)];
      return [
        {
          kind: "submenu",
          id: part.id,
          look: { titleKey: part.titleKey, icon: part.icon, fromPlugin: false },
          children: part.items.map(titled),
        },
      ];
    }),
  );
  return separated([...own, others]);
}

/** The entries of the groups in one list, a separator before each group but the first; empty ones are left out. */
function separated(groups: readonly (readonly MenuEntry[])[]): readonly MenuEntry[] {
  return groups
    .filter((group) => group.length > 0)
    .flatMap((group, index) =>
      group.map((entry, at) =>
        index > 0 && at === 0 ? { ...entry, separatorBefore: true as const } : entry,
      ),
    );
}

function withoutGroup({
  group: _group,
  ...item
}: MenuCommandEntry & { readonly group?: unknown }): MenuCommandEntry {
  return item;
}
