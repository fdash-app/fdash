import type { PluginDto } from "@fdash-app/contracts";
import { describe, expect, it } from "vitest";
import { pluginCommandId } from "../commands/plugin-command-id.ts";
import { buildKeymap, DEFAULT_DESKTOP_KEYMAP } from "./keymap.ts";
import { pluginKeymap } from "./plugin-keymap.ts";
import { shortcutId } from "./plugin-shortcuts.ts";

const plugin = (id: string, commands: Record<string, string[]>, more: Partial<PluginDto> = {}) =>
  ({
    ...{ id, name: id, status: "enabled" },
    commands: Object.entries(commands).map(([name, keys]) => ({ id: `${id}.${name}`, title: name, keys })),
    ...more,
  }) as PluginDto;
const zip = plugin("zip", { pack: ["Alt+F5"], unpack: ["Alt+F9"] });
const PACK = pluginCommandId("zip.pack");

describe("the keys of plugin commands", () => {
  it("run the command, and the user can change them", () => {
    const defaults = { ...DEFAULT_DESKTOP_KEYMAP, ...pluginKeymap([zip]) };
    expect(buildKeymap(defaults).commandFor("Alt+F5")).toBe(PACK);
    const changed = buildKeymap(defaults, { [PACK]: ["Ctrl+Alt+P"] });
    expect(changed.commandFor("Alt+F5")).toBeUndefined();
    expect(changed.commandFor("Ctrl+Alt+P")).toBe(PACK);
  });

  it("are not given when fdash, the browser or a plugin before has them", () => {
    const greedy = plugin("greedy", { copy: ["F5", "Ctrl+W", "Escape", "Ctrl+Alt+P"], pack: ["Alt+F5"] });
    const keys = {
      [pluginCommandId("greedy.copy")]: ["Ctrl+Alt+P"],
      [pluginCommandId("greedy.pack")]: ["Alt+F5"],
    };
    // Whatever order the server lists them in.
    for (const plugins of [
      [zip, greedy],
      [greedy, zip],
    ])
      expect(pluginKeymap(plugins)).toEqual({
        ...keys,
        [PACK]: [],
        [pluginCommandId("zip.unpack")]: ["Alt+F9"],
      });
  });

  it("give way to what the user set, which the settings show", () => {
    const defaults = { ...DEFAULT_DESKTOP_KEYMAP, ...pluginKeymap([zip]) };
    const keymap = buildKeymap(defaults, { "view.refresh": ["Alt+F5"] });
    expect(keymap.commandFor("Alt+F5")).toBe("view.refresh");
    expect(keymap.conflicts).toEqual([{ chord: "Alt+F5", commandIds: ["view.refresh", PACK] }]);
  });

  it("are none while the plugin is off, and take nothing from the shortcuts of screens", () => {
    expect(pluginKeymap([{ ...zip, status: "disabled" }])).toEqual({});
    const screens = [
      { id: "zip.all", title: "All", shortcuts: [{ id: "pack", title: "Pack", keys: ["Alt+F5"] }] },
    ];
    expect(pluginKeymap([{ ...zip, screens }])).toMatchObject({
      [PACK]: ["Alt+F5"],
      [shortcutId("zip.all", "pack")]: ["Alt+F5"],
    });
  });
});
