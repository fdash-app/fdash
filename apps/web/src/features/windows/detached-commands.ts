import {
  CommandRegistry,
  DETACHED_VIEWER_COMMANDS,
  DETACHED_WINDOW_COMMANDS,
  type DetachedWindowContext,
  JOB_COMMANDS,
  type JobsContext,
  PLUGIN_TAB_COMMANDS,
  type PluginTabContext,
  STATUS_COMMANDS,
  type StatusCommandContext,
  VIEWER_SWITCH_COMMAND,
  type ViewerChoiceContext,
} from "@fdash-app/web-core";

export type DetachedContext = DetachedWindowContext &
  PluginTabContext &
  ViewerChoiceContext &
  JobsContext &
  StatusCommandContext;

/** All commands of a window with one tab: its own, those about what the tab shows, and those of its jobs and messages. */
export function detachedCommandRegistry(): CommandRegistry<DetachedContext> {
  const registry = new CommandRegistry<DetachedContext>();
  for (const command of [
    ...DETACHED_WINDOW_COMMANDS,
    VIEWER_SWITCH_COMMAND,
    ...DETACHED_VIEWER_COMMANDS,
    ...PLUGIN_TAB_COMMANDS,
    ...JOB_COMMANDS,
    ...STATUS_COMMANDS,
  ])
    registry.register(command);
  return registry;
}
