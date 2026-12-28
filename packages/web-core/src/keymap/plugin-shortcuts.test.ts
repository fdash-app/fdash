import type { PluginDto } from "@fdash-app/contracts";
import { describe, expect, it } from "vitest";
import type { KeyInput } from "./chord.ts";
import { buildKeymap, knownOverrides } from "./keymap.ts";
import {
  pageShortcuts,
  pluginShortcuts,
  shortcutId,
  shortcutKeymap,
  shortcutName,
} from "./plugin-shortcuts.ts";
import { recordKey, resolveConflict, startRecording, startShortcutEditor } from "./shortcut-editor.ts";
import { shortcutSections } from "./shortcut-sections.ts";

const find = { id: "find", title: "Find", keys: ["Ctrl+F"] };
const plugin = (name: string, screens: PluginDto["screens"], status = "enabled") =>
  ({ id: name.toLowerCase(), name, status, screens }) as PluginDto;

const PLUGINS = [
  plugin("Shelf", [
    {
      ...{ id: "shelf.books", title: "Books" },
      shortcuts: [
        find,
        { id: "next", title: "Next book", keys: ["N"] },
        { id: "drop", title: "Drop", keys: [] },
      ],
    },
    { id: "shelf.films", title: "Films", shortcuts: [{ ...find, title: "Find a film" }] },
    { id: "shelf.plain", title: "Plain" },
  ]),
  plugin("Off", [{ id: "off.one", title: "One", shortcuts: [find] }], "disabled"),
  plugin("Notes", [{ id: "notes.all", title: "Notes", shortcuts: [find] }]),
];
const SHORTCUTS = pluginShortcuts(PLUGINS);
const [FIND, NEXT, DROP] = ["find", "next", "drop"].map((name) => shortcutId("shelf.books", name)) as [
  string,
  string,
  string,
];
const DEFAULTS = { "app.find": ["Ctrl+F"], "app.copy": ["F5"], ...shortcutKeymap(SHORTCUTS) };

const press = (code: string, mods: Partial<KeyInput> = {}): KeyInput => ({
  ...{ code, key: "", ctrlKey: false, altKey: false, shiftKey: false, metaKey: false },
  ...mods,
});

describe("the shortcuts of plugins", () => {
  it("are those of the plugins that are on, each in its screen", () => {
    expect(SHORTCUTS.map(({ screenTitle, title }) => `${screenTitle}: ${title}`)).toEqual([
      "Shelf › Books: Find",
      "Shelf › Books: Next book",
      "Shelf › Books: Drop",
      "Shelf › Films: Find a film",
      "Notes: Find",
    ]);
    expect(shortcutName(FIND)).toBe("find");
  });

  it("hold only in their screen and take no key from a command", () => {
    const keymap = buildKeymap(DEFAULTS, { [NEXT]: ["F5"] });
    expect(keymap.commandFor("Ctrl+F")).toBe("app.find");
    expect(keymap.commandFor("F5")).toBe("app.copy");
    expect(keymap.shortcutFor("shelf.books", "Ctrl+F")).toBe(FIND);
    expect(keymap.shortcutFor("shelf.books", "F5")).toBe(NEXT);
    expect(keymap.shortcutFor("shelf.books", "N")).toBeUndefined();
    expect(keymap.shortcutFor("shelf.films", "F5")).toBeUndefined();
    expect(keymap.shortcutFor("shelf.plain", "Ctrl+F")).toBeUndefined();
    expect(keymap.conflicts).toEqual([]);
  });

  it("never get a key that fdash keeps, whatever was stored", () => {
    const keymap = buildKeymap(DEFAULTS, { [NEXT]: ["Escape", "Tab", "M"], "app.copy": ["Escape"] });
    expect(keymap.chordsOf(NEXT)).toEqual(["M"]);
    expect(keymap.commandFor("Escape")).toBe("app.copy");
  });

  it("are also those of viewers and pages, which are told the keys that hold now", () => {
    const place = { page: "ui/index.html", fileTypes: [], extensions: [], mimeTypes: [], mobile: true };
    const viewer = {
      ...place,
      id: "shelf.scan",
      title: "Scan",
      shortcuts: [find, { ...find, id: "turn", keys: [] }],
    };
    const page = { ...place, id: "shelf.plan", title: "Plan", shortcuts: [find] };
    const shelf = { ...PLUGINS[0], viewers: [viewer], pages: [page] } as PluginDto;
    const shortcuts = pluginShortcuts([shelf]);
    expect(shortcuts.slice(0, 3).map(({ screenTitle, title }) => `${screenTitle}: ${title}`)).toEqual([
      "Shelf › Scan: Find",
      "Shelf › Scan: Find",
      "Shelf › Plan: Find",
    ]);
    const keymap = buildKeymap(shortcutKeymap(shortcuts), {
      [shortcutId("shelf.scan", "find")]: ["F7", "+"],
    });
    const told = (id: string, names: string[]) => pageShortcuts({ id, shortcuts: names }, keymap);
    expect(told("shelf.scan", ["find", "turn"])).toEqual({ find: ["F7", "+"], turn: [] });
    expect(told("shelf.plan", ["find"])).toEqual({ find: ["Ctrl+F"] });
  });

  it("tell a page a key only at the shortcut that has it: what the user set goes before what an update adds", () => {
    const shortcuts = ["note", "next"].map((id) => ({ id: shortcutId("shelf.scan", id), keys: ["N"] }));
    const defaults = Object.fromEntries(shortcuts.map(({ id, keys }) => [id, keys]));
    const keymap = buildKeymap(defaults, { [shortcutId("shelf.scan", "next")]: ["N"] });
    expect(pageShortcuts({ id: "shelf.scan", shortcuts: ["note", "next"] }, keymap)).toEqual({
      note: [],
      next: ["N"],
    });
  });

  it("keep what the user set while the plugin has them, and are left out without it", () => {
    const stored = { [FIND]: ["F3"], "shortcut.gone.screen.find": ["F4"] };
    expect(knownOverrides(DEFAULTS, stored, () => false)).toEqual({ [FIND]: ["F3"] });
  });
});

describe("the page of the shortcuts with those of plugins", () => {
  const commands = [
    { id: "app.find", title: "Find files", group: "panels" as const },
    { id: "app.copy", title: "Copy", group: "files" as const },
    ...SHORTCUTS.map(({ id, title, screenId, screenTitle }) => ({
      ...{ id, title, screen: { id: screenId, title: screenTitle } },
    })),
  ];
  const sectionsOf = (editor = startShortcutEditor(DEFAULTS)) =>
    shortcutSections(editor, commands, "", (a, b) => a.localeCompare(b));

  it("has them after the commands, a section for each screen", () => {
    expect(sectionsOf().map(({ title, rows }) => [title, rows.map((row) => row.title)])).toEqual([
      [{ group: "files" }, ["Copy"]],
      [{ group: "panels" }, ["Find files"]],
      [{ screen: "Shelf › Books" }, ["Drop", "Find", "Next book"]],
      [{ screen: "Shelf › Films" }, ["Find a film"]],
      [{ screen: "Notes" }, ["Find"]],
    ]);
  });

  it("says which command does not hear a key in the screen, and that is no conflict", () => {
    const rows = sectionsOf().flatMap((section) => section.rows);
    const row = rows.find(({ commandId }) => commandId === FIND);
    expect(row?.covers).toEqual([{ chord: "Ctrl+F", others: ["app.find"] }]);
    expect(rows.flatMap(({ conflicts }) => conflicts)).toEqual([]);
    expect(rows.find(({ commandId }) => commandId === "app.find")?.covers).toEqual([]);
  });

  it("asks only when another one of the same screen has the key, and refuses those fdash keeps", () => {
    const recording = startRecording(startShortcutEditor(DEFAULTS), DROP);
    const free = recordKey(recording, press("F5"));
    expect(free).toMatchObject({ notice: null, bindings: { [DROP]: ["F5"], "app.copy": ["F5"] } });
    const asked = recordKey(recording, press("KeyF", { ctrlKey: true }));
    expect(asked.notice).toEqual({ kind: "conflict", commandId: DROP, chord: "Ctrl+F", others: [FIND] });
    expect(resolveConflict(asked, "replace").bindings).toMatchObject({
      ...{ [DROP]: ["Ctrl+F"], [FIND]: [], "app.find": ["Ctrl+F"] },
      [shortcutId("notes.all", "find")]: ["Ctrl+F"],
    });
    const kept = recordKey(recording, press("Enter"));
    expect(kept).toMatchObject({ notice: { kind: "kept", commandId: DROP, chord: "Enter" } });
    expect(kept.bindings[DROP]).toEqual([]);
  });
});
