import { describe, expect, it } from "vitest";
import { ENABLED_MODULES } from "../modules/registry.ts";
import { LISTED_ONLY_WHEN_ENABLED } from "./action-bar.ts";
import { DEFAULT_ACTION_BAR_ORDER, reorderActionBar } from "./action-bar-order.ts";
import { layoutCommandIds, partCommandIds } from "./menu-layout.ts";
import {
  APP_MENU_COMMAND_IDS,
  actionBarItems,
  FILE_MENU_COMMAND_IDS,
  type MenuCommandEntry,
  type MenuEntry,
  type MenuState,
  menuAttention,
  menuCommandIds,
  menuEntries,
} from "./menus.ts";
import { PATH_MENU_COMMAND_IDS, TAB_MENU } from "./tab-commands.ts";

/** The commands feature modules add to a menu entry by entry, those of a submenu too. */
const added = ENABLED_MODULES.menus.map((entry) => ({
  menu: entry.menu,
  ids: partCommandIds(entry.entry),
  onlyWhenEnabled: entry.onlyWhenEnabled === true,
}));

/** Ids without the entries feature modules add (each module tests its own place). */
const withoutModules = (ids: readonly string[]): string[] =>
  ids.filter(
    (id) =>
      !ENABLED_MODULES.actionBar.some((entry) => entry.commandId === id) &&
      !added.some((entry) => entry.ids.includes(id)),
  );

const state = (enabled: readonly string[], overrides: Partial<MenuState> = {}): MenuState => ({
  selectionMode: false,
  selectionCount: 0,
  showsFolder: true,
  canPaste: false,
  actionBar: { order: DEFAULT_ACTION_BAR_ORDER, slots: { browsing: 7, selection: 6 } },
  isEnabled: (id) => enabled.includes(id),
  lookOf: (id) => ({
    titleKey: id,
    icon: id === "entry.delete" ? "delete" : id === "clipboard.copy" ? "copy" : "command",
    fromPlugin: false,
  }),
  ...overrides,
});

/** The command entries of a menu's top level. */
const commands = (entries: readonly MenuEntry[]): readonly MenuCommandEntry[] =>
  entries.flatMap((entry) => (entry.kind === "command" ? [entry] : []));

describe("the More menu", () => {
  it("lists the rest of the mode's list after the bar's icons, those that cannot run too", () => {
    // Download (and module entries like it) is listed only where it applies.
    expect(menuCommandIds("more", state([]))).toEqual(
      DEFAULT_ACTION_BAR_ORDER.browsing
        .slice(6)
        .filter((id) => id !== "clipboard.paste")
        .slice(1)
        .filter((id) => !LISTED_ONLY_WHEN_ENABLED.has(id)),
    );
    const entries = commands(menuEntries("more", state(["entry.download"]), () => []));
    expect(entries.find((entry) => entry.commandId === "entry.download")?.enabled).toBe(true);
    expect(entries.find((entry) => entry.commandId === "entry.delete")?.enabled).toBe(false);
  });

  it("follows the bar's slots and the user's order, and never repeats a bar item", () => {
    const narrow = state([], {
      actionBar: { order: DEFAULT_ACTION_BAR_ORDER, slots: { browsing: 3, selection: 2 } },
    });
    expect(withoutModules(menuCommandIds("more", narrow)).slice(0, 2)).toEqual([
      "view.sortMenu",
      "view.refresh",
    ]);
    const refresh = DEFAULT_ACTION_BAR_ORDER.browsing.indexOf("view.refresh");
    const order = reorderActionBar(DEFAULT_ACTION_BAR_ORDER, "browsing", refresh, 99);
    const moved = state([], { actionBar: { order, slots: { browsing: 7, selection: 6 } } });
    expect(menuCommandIds("more", moved).at(-1)).toBe("view.refresh");
    for (const current of [narrow, moved, state([], { selectionMode: true, selectionCount: 2 })]) {
      const icons = actionBarItems(current).flatMap((item) =>
        item.kind === "command" ? [item.commandId] : [],
      );
      expect(menuCommandIds("more", current).filter((id) => icons.includes(id))).toEqual([]);
    }
  });

  it("keeps the bar's own commands enabled", () => {
    const items = actionBarItems(state(["selection.all", "view.refresh", "folder.create"]));
    const enabled = items.flatMap((item) =>
      item.kind === "command" && item.enabled ? [item.commandId] : [],
    );
    expect(enabled).toEqual(["folder.create", "selection.all", "view.refresh"]);
  });

  it("lists only actions on the entries or the folder, never navigation, tabs, path, bookmarks or jobs", () => {
    const elsewhere = [
      "navigate.parent",
      "navigate.back",
      "navigate.forward",
      "tab.new",
      "tab.close",
      "tab.duplicate",
      "tab.toggleLock",
      "path.edit",
      "path.copy",
      "jobs.toggle",
      "selection.clear",
    ];
    for (const selectionMode of [false, true]) {
      const ids = menuCommandIds("more", state(elsewhere, { selectionMode, selectionCount: 1 }));
      expect(ids.filter((id) => elsewhere.includes(id))).toEqual([]);
    }
  });

  it("moves the selection menu's commands out of the lists in selection mode", () => {
    const current = state([], { selectionMode: true, selectionCount: 2 });
    const items = actionBarItems(current);
    expect(items.map((item) => (item.kind === "menu" ? `menu:${item.menu}` : item.commandId))).toEqual([
      "entry.delete",
      "clipboard.copy",
      "clipboard.cut",
      "entry.rename",
      "entry.edit",
      "menu:more",
    ]);
    expect(menuCommandIds("more", current)).toEqual([
      "selection.info",
      "folder.create",
      "file.upload",
      "entry.view",
      "entry.openWith",
    ]);
    expect(menuCommandIds("selection", current)).toEqual(["selection.all", "selection.invert"]);
  });
});

describe("Copy to and Move to", () => {
  it("are gone from every menu: Copy or Cut, then Paste where the items go (owner decision 2026-12-20)", () => {
    const all = (selectionMode: boolean) =>
      (["file", "tab", "path", "app", "sort", "selection", "more"] as const).flatMap((menu) =>
        menuCommandIds(menu, state(["file.copyTo", "file.moveTo"], { selectionMode, selectionCount: 1 })),
      );
    const lists = [
      all(false),
      all(true),
      DEFAULT_ACTION_BAR_ORDER.browsing,
      DEFAULT_ACTION_BAR_ORDER.selection,
    ];
    for (const ids of [...lists, FILE_MENU_COMMAND_IDS]) {
      expect(ids).not.toContain("file.copyTo");
      expect(ids).not.toContain("file.moveTo");
    }
  });
});

describe("the tab menu", () => {
  it("lists the move to a new window only where it can run", () => {
    expect(menuCommandIds("tab", state([]))).not.toContain("tab.detach");
    expect(menuCommandIds("tab", state(["tab.detach"]))).toContain("tab.detach");
    expect(menuCommandIds("tab", state([]))).not.toContain("tab.pluginSettings");
    expect(menuCommandIds("tab", state([]))).not.toContain("tab.resetScreen");
    expect(menuCommandIds("tab", state(["tab.resetScreen"]))).toContain("tab.resetScreen");
  });

  it("lists its commands, disabled ones too, and a module's entry only while it can run", () => {
    const core = withoutModules(menuCommandIds("tab", state([])));
    expect(core).toEqual([
      "tab.close",
      "tab.closeOthers",
      "tab.closeAll",
      "tab.moveToOther",
      "tab.copyToOther",
      "tab.moveLeft",
      "tab.moveRight",
      "tab.duplicate",
      "tab.toggleLock",
      "tab.setHome",
    ]);
    for (const { ids, onlyWhenEnabled } of added.filter((entry) => entry.menu === "tab")) {
      const listed = (enabled: readonly string[]) =>
        menuCommandIds("tab", state(enabled)).filter((id) => ids.includes(id));
      expect(listed(ids)).toEqual(ids);
      if (onlyWhenEnabled) expect(listed([])).toEqual([]);
    }
  });

  it("is divided into closing, the tab itself and its folder, with the rest in submenus", () => {
    const own = layoutCommandIds(TAB_MENU);
    const chords = (id: string) => (id === "tab.moveLeft" ? ["Alt+Shift+Comma"] : []);
    const entries = menuEntries("tab", state(own), chords).filter((entry) =>
      entry.kind === "command"
        ? own.includes(entry.commandId)
        : own.includes(entry.children[0]?.commandId ?? ""),
    );
    expect(entries.map((entry) => (entry.kind === "command" ? entry.commandId : `${entry.id} >`))).toEqual([
      "tab.close",
      "tab.closeMore >",
      "viewer.switch",
      "tab.pluginSettings",
      "tab.detach",
      "viewer.attach",
      "tab.move >",
      "tab.duplicate",
      "tab.toggleLock",
      "tab.resetScreen",
      "tab.setHome",
    ]);
    const move = entries.find((entry) => entry.kind === "submenu" && entry.id === "tab.move");
    // Short titles under the submenu's; the shortcut stays on the command.
    expect(
      move?.kind === "submenu" ? move.children.map((it) => [it.look.titleKey, it.shortcut]) : [],
    ).toEqual([
      ["tabMenu.move.toOther", null],
      ["tabMenu.move.copyToOther", null],
      ["tabMenu.move.left", "Alt+Shift+Comma"],
      ["tabMenu.move.right", null],
    ]);
  });

  it("lists Set as home only on a tab that shows a folder, though it can run on others", () => {
    expect(menuCommandIds("tab", state(["tab.setHome"], { showsFolder: false }))).not.toContain(
      "tab.setHome",
    );
  });

  it("starts each group but the first with a separator, whatever it starts with now", () => {
    const starts = (enabled: readonly string[]) =>
      menuEntries("tab", state(enabled), () => []).flatMap((entry) =>
        entry.separatorBefore === true ? [entry.kind === "command" ? entry.commandId : entry.id] : [],
      );
    expect(starts(["viewer.switch"])[0]).toBe("viewer.switch");
    expect(starts([])[0]).toBe("tab.move");
  });
});

describe("the app menu (the logo in the header, owner decision 2026-12-21)", () => {
  it("lists Upload, Settings and About in order, those that cannot run too, with icons and key hints", () => {
    expect(menuCommandIds("app", state([]))).toEqual(["file.upload", "settings.open", "app.about"]);
    const entries = commands(
      menuEntries("app", state(["settings.open", "app.about"]), (id) =>
        id === "settings.open" ? ["Ctrl+,"] : [],
      ),
    );
    expect(entries.map((entry) => [entry.commandId, entry.enabled, entry.shortcut])).toEqual([
      ["file.upload", false, null],
      ["settings.open", true, "Ctrl+,"],
      ["app.about", true, null],
    ]);
    expect(entries.map((entry) => entry.look.titleKey)).toEqual([
      "file.upload",
      "settings.open",
      "app.about",
    ]);
  });

  it("marks the entries that ask for attention, and the menu with the first of them (brief 11.11)", () => {
    const attentionOf = (id: string) => (id === "settings.open" ? "restart.pending" : undefined);
    const entries = commands(menuEntries("app", state([], { attentionOf }), () => []));
    expect(entries.map((entry) => entry.attention)).toEqual([undefined, "restart.pending", undefined]);
    expect(menuAttention("app", state([], { attentionOf }))).toBe("restart.pending");
    expect(menuAttention("app", state([]))).toBeUndefined();
    expect(menuAttention("file", state([], { attentionOf }))).toBeUndefined();
  });

  it("offers neither bookmarks nor jobs (the path rows' stars and the status line do) and lists no plugin commands", () => {
    const ids = menuCommandIds("app", state(["plugin:x.y"], { pluginCommandIds: ["plugin:x.y"] }));
    expect(ids).toEqual(APP_MENU_COMMAND_IDS);
    expect(ids).not.toContain("places.show");
    expect(ids).not.toContain("jobs.toggle");
    expect(new Set(ids).size).toBe(ids.length);
  });
});

describe("other menus", () => {
  it("lists the path menu and Sort as they are", () => {
    expect(menuCommandIds("path", state([]))).toEqual(PATH_MENU_COMMAND_IDS);
    expect(menuCommandIds("sort", state([]))).toContain("view.sortBy.mtime");
  });
});

describe("the file context menu", () => {
  it("lists what can be done with the items and in the folder, disabled ones too", () => {
    // Download only while it applies (one file).
    expect(menuCommandIds("file", state([]))).toEqual(
      FILE_MENU_COMMAND_IDS.filter((id) => id !== "entry.download"),
    );
    expect(withoutModules(menuCommandIds("file", state(["entry.download"])))).toEqual(FILE_MENU_COMMAND_IDS);
    expect(FILE_MENU_COMMAND_IDS).toEqual(
      expect.arrayContaining([
        "entry.open",
        "entry.openInNewTab",
        "clipboard.copy",
        "entry.delete",
        "selection.info",
      ]),
    );
  });

  it("gives each item its look, whether it can run and the first chord bound to it as the hint", () => {
    const chords: Readonly<Record<string, readonly string[]>> = {
      "entry.delete": ["F8", "Delete"],
      "clipboard.copy": ["Ctrl+C"],
    };
    const entries = commands(menuEntries("file", state(["entry.delete"]), (id) => chords[id] ?? []));
    expect(entries.find((entry) => entry.commandId === "entry.delete")).toEqual({
      kind: "command",
      commandId: "entry.delete",
      look: { titleKey: "entry.delete", icon: "delete", fromPlugin: false },
      enabled: true,
      shortcut: "F8",
    });
    expect(entries.find((entry) => entry.commandId === "clipboard.copy")).toEqual({
      kind: "command",
      commandId: "clipboard.copy",
      look: { titleKey: "clipboard.copy", icon: "copy", fromPlugin: false },
      enabled: false,
      shortcut: "Ctrl+C",
    });
    expect(entries.find((entry) => entry.commandId === "entry.openInNewTab")?.shortcut).toBeNull();
  });
});

describe("plugin commands the user put on the action bar (owner 2026-12-21)", () => {
  const UNPACK = "plugin.zip.extractHere";
  const order = {
    browsing: [UNPACK, ...DEFAULT_ACTION_BAR_ORDER.browsing],
    selection: DEFAULT_ACTION_BAR_ORDER.selection,
  };
  const withUnpack = (enabled: readonly string[]) =>
    state(enabled, {
      actionBar: { order, slots: { browsing: 4, selection: 6 } },
      pluginCommandIds: [UNPACK],
    });
  const icons = (current: MenuState) =>
    actionBarItems(current).flatMap((item) => (item.kind === "command" ? [item.commandId] : []));

  it("shows the command at its place where it can run (a .zip), and not twice in More", () => {
    const zip = withUnpack([UNPACK]);
    expect(icons(zip)).toEqual([UNPACK, "folder.create", "selection.all"]);
    expect(menuCommandIds("more", zip)).not.toContain(UNPACK);
    // The file menu still lists it.
    expect(menuCommandIds("file", zip)).toContain(UNPACK);
  });

  it("hides it where its when clause does not hold (a .txt) or its plugin is gone; the rest moves up", () => {
    const txt = withUnpack([]);
    expect(icons(txt)).toEqual(["folder.create", "selection.all", "view.sortMenu"]);
    expect(menuCommandIds("more", txt)).not.toContain(UNPACK);
  });

  it("lists it in More at its place when the bar has no room for it", () => {
    const moved = state([UNPACK], {
      actionBar: {
        order: { ...order, browsing: [...DEFAULT_ACTION_BAR_ORDER.browsing, UNPACK] },
        slots: { browsing: 4, selection: 6 },
      },
      pluginCommandIds: [UNPACK],
    });
    const more = menuCommandIds("more", moved);
    expect(more.filter((id) => id === UNPACK)).toEqual([UNPACK]);
    expect(icons(moved)).not.toContain(UNPACK);
  });

  it("leaves More's plugin commands alone in the mode whose list does not hold them", () => {
    const selection = state([UNPACK], {
      selectionMode: true,
      selectionCount: 1,
      actionBar: { order, slots: { browsing: 4, selection: 6 } },
      pluginCommandIds: [UNPACK],
    });
    expect(menuCommandIds("more", selection).at(-1)).toBe(UNPACK);
  });
});
