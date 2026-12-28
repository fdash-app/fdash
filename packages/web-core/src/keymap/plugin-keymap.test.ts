import type { PluginDto } from "@fdash-app/contracts";
import { describe, expect, it } from "vitest";
import { pluginCommandId } from "../commands/plugin-command-id.ts";
import { buildKeymap, DEFAULT_DESKTOP_KEYMAP } from "./keymap.ts";
import { pluginKeymap, recommendedKeys } from "./plugin-keymap.ts";
import { shortcutId } from "./plugin-shortcuts.ts";
import { startShortcutEditor } from "./shortcut-editor.ts";
import { shortcutSections } from "./shortcut-sections.ts";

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

  it("are compared as fdash writes them, however the manifest does", () => {
    const sloppy = plugin("a", { all: ["Ctrl+a", "Alt+t", "Alt+r", "Ctrl+w", "Ctrl+Kye"], print: ["Alt+p"] });
    const other = plugin("b", { print: ["Alt+P"] });
    const keys = pluginKeymap([sloppy, other]);
    expect(Object.values(keys)).toEqual([[], ["Alt+P"], []]);
    const keymap = buildKeymap({ ...DEFAULT_DESKTOP_KEYMAP, ...keys });
    expect(keymap.conflicts).toEqual([]);
    expect(keymap.commandFor("Ctrl+A")).toBe("selection.all");
  });

  it("are never keys that type a character, which the filter and the signs of fdash need", () => {
    const typing = [
      "N",
      "Shift+N",
      "8",
      "Shift+8",
      "Slash",
      "Minus",
      "IntlYen",
      "NumpadMultiply",
      "Numpad1",
      "Space",
      "+",
    ];
    const others = ["Alt+N", "Ctrl+8", "Meta+J", "Shift+F9", "Shift+Delete", "Shift+NumpadEnter", "Pause"];
    const keys = pluginKeymap([plugin("a", { all: [...typing, ...others] })]);
    expect(Object.values(keys)).toEqual([others]);
  });

  it("that were not given say who has them, until the user sets others", () => {
    const greedy = plugin("greedy", { all: ["F5", "Ctrl+W", "Alt+F5", "Alt+Shift+F2", "N"] });
    const [ALL, CHECKED] = ["greedy.all", "zip.pack"].map(pluginCommandId) as [string, string];
    const asked = recommendedKeys([greedy, zip]);
    const commands = [ALL, CHECKED, "entry.copy"].map((id) => ({
      ...{ id, title: id },
      ...(asked[id] === undefined ? {} : { recommended: asked[id] }),
    }));
    const missed = (overrides: Record<string, string[]>) => {
      const editor = startShortcutEditor(
        { ...DEFAULT_DESKTOP_KEYMAP, ...pluginKeymap([greedy, zip]) },
        overrides,
      );
      const rows = shortcutSections(editor, commands, "", (a, b) => a.localeCompare(b)).flatMap(
        (section) => section.rows,
      );
      return Object.fromEntries(rows.map(({ commandId, notGiven }) => [commandId, notGiven]));
    };
    expect(missed({})).toEqual({
      [ALL]: [
        { chord: "F5", why: { usedBy: "entry.copy" } },
        { chord: "Ctrl+W", why: "reserved" },
        { chord: "N", why: "types" },
      ],
      [CHECKED]: [{ chord: "Alt+F5", why: { usedBy: ALL } }],
      "entry.copy": [],
    });
    expect(missed({ [CHECKED]: ["Ctrl+Alt+P"] })[CHECKED]).toEqual([]);
    // The user freed it, so nothing has it now.
    expect(missed({ [ALL]: [] })[CHECKED]).toEqual([]);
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
