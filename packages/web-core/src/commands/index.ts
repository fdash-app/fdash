/** The command registry, the commands and what bars and menus offer. */
export {
  type ActionBarInput,
  type ActionBarItem,
  type ActionBarMenu,
  actionBar,
  barMenu,
  MENU_OPENING_COMMANDS,
  SELECTION_MENU_COMMAND_IDS,
  SORT_COMMAND_IDS,
  shownOnBar,
} from "./action-bar.ts";
export * from "./action-bar-order.ts";
export * from "./action-bar-plugins.ts";
export { type BarBadge, type BarItem, functionKeyItems } from "./bar-items.ts";
export { BROWSE_COMMANDS } from "./browse-commands.ts";
export type { BrowseContext } from "./browse-context.ts";
export type { CommandGroup } from "./command-group.ts";
export * from "./command-icons.ts";
export {
  type CommandLook,
  type CommandVariant,
  commandLook,
  type LookSource,
  lookTitle,
  variant,
} from "./command-look.ts";
export { type Command, type CommandOutcome, CommandRegistry, commandTitle } from "./command-registry.ts";
export { CORE_COMMANDS, type CoreCommandContext } from "./core-commands.ts";
export {
  type ActionItem,
  actionItems,
  FILE_COMMANDS,
  type FileAction,
  type FileContext,
  type TargetRequest,
} from "./file-commands.ts";
export { groupedTitle } from "./grouped-title.ts";
export { type InlineRename, renameUi } from "./inline-rename.ts";
export {
  actionBarItems,
  barCategory,
  type CommandMenuKind,
  FILE_MENU_COMMAND_IDS,
  type MenuCommandEntry,
  type MenuEntry,
  type MenuState,
  type MenuSubmenuEntry,
  menuAttention,
  menuCommandIds,
  menuEntries,
} from "./menus.ts";
export { chooseCrumb, navigateIn, parentOf, showFileFrom } from "./navigation.ts";
export { type PlatformInfo, WEB_PLATFORM } from "./platform-info.ts";
export { isPluginCommandId, pluginCommandId } from "./plugin-command-id.ts";
export { type LayoutSurface, SHELL_COMMANDS, type ShellCommandContext } from "./shell-commands.ts";
export { opensWithSystem } from "./system-open.ts";
export {
  PATH_MENU_COMMAND_IDS,
  PLUGIN_TAB_COMMANDS,
  type PluginTabContext,
  TAB_MENU,
  TAB_MENU_COMMANDS,
  type TabMenuContext,
} from "./tab-commands.ts";
export { placeTab, type TabMoveNote, type TabPlaceContext, type TabPlacement } from "./tab-place.ts";
export {
  type WhenContext,
  type WhenContextSource,
  whenContext,
  whenLookup,
} from "./when-context.ts";
