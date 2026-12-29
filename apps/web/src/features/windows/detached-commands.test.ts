import { DETACHED_MENU_STATE, menuCommandIds } from "@fdash-app/web-core";
import { expect, it } from "vitest";
import { detachedCommandRegistry } from "./detached-commands.ts";

it("lists of the tab's menu what a window of its own can do", () => {
  const registry = detachedCommandRegistry();
  const listed = (runs: (id: string) => boolean) =>
    menuCommandIds("tab", {
      ...DETACHED_MENU_STATE,
      has: (id) => registry.get(id) !== undefined,
      isEnabled: runs,
      lookOf: (id) => ({ titleKey: id, icon: "command", fromPlugin: false }),
    });
  expect(listed(() => true)).toEqual([
    "tab.close",
    "viewer.switch",
    "tab.pluginSettings",
    "viewer.attach",
    "tab.resetScreen",
  ]);
  // A page of a plugin's own in a frame.
  expect(listed((id) => ["tab.close", "tab.pluginSettings", "viewer.attach"].includes(id))).toEqual([
    "tab.close",
    "tab.pluginSettings",
    "viewer.attach",
  ]);
});
