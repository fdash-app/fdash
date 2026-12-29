import type { PluginDto } from "@fdash-app/contracts";
import { describe, expect, it } from "vitest";
import { barMenu } from "../../commands/action-bar.ts";
import {
  type ActionBarOrder,
  DEFAULT_ACTION_BAR_ORDER,
  decodeActionBarOrder,
  encodeActionBarOrder,
} from "../../commands/action-bar-order.ts";
import { inCategories } from "../../commands/command-group.ts";
import { commandLook, lookTitle } from "../../commands/command-look.ts";
import type { Command } from "../../commands/command-registry.ts";
import { CORE_COMMANDS, type CoreCommandContext } from "../../commands/core-commands.ts";
import { groupedTitle } from "../../commands/grouped-title.ts";
import {
  actionBarItems,
  barCategory,
  type CommandMenuKind,
  type MenuEntry,
  type MenuState,
  menuEntries,
} from "../../commands/menus.ts";
import { pluginCommandId } from "../../commands/plugin-command-id.ts";
import { pluginCommands, pluginMenuCommandIds } from "../../plugins/plugin-commands.ts";

type CommandDto = PluginDto["commands"][number];

const command = (id: string, title: string, shortTitle?: string): CommandDto => ({
  id,
  title,
  placements: ["contextMenu"],
  keys: [],
  category: "new",
  ...(shortTitle === undefined ? {} : { shortTitle }),
});

const plugin = (commands: readonly CommandDto[]): PluginDto => ({
  id: "editor",
  name: "editor",
  version: "1.0.0",
  source: "builtin",
  status: "enabled",
  permissions: { fs: "read", network: [] },
  commands: [...commands],
});

const TEXT = command("editor.text", "New text file", "Text file");
const LINK = command("editor.link", "New link", "Link");
const TEXT_ID = pluginCommandId("editor.text");

const TITLES: Readonly<Record<string, string>> = {
  "commands.folder.create": "New folder",
  "commands.folder.createShort": "Folder",
  "commandCategories.new": "New",
};
const translate = (key: string) => TITLES[key] ?? key;

interface Shown {
  readonly plugins?: readonly CommandDto[];
  readonly order?: ActionBarOrder;
  readonly disabled?: readonly string[];
}

/** The state of the menus with fdash's commands and a plugin's in the category "New". */
function menuState({ plugins = [], order = DEFAULT_ACTION_BAR_ORDER, disabled = [] }: Shown = {}): MenuState {
  const registered = pluginCommands([plugin(plugins)]);
  const commands = new Map([...CORE_COMMANDS, ...registered].map((each) => [each.id, each]));
  return {
    selectionMode: false,
    selectionCount: 0,
    showsFolder: true,
    hasDraft: false,
    actionBar: { order, slots: { browsing: 5, selection: 5 } },
    isEnabled: (id) => !disabled.includes(id),
    lookOf: (id) => commandLook(commands.get(id), id),
    pluginCommandIds: pluginMenuCommandIds(registered),
    groupOf: (id) => commands.get(id)?.group,
    titleOf: (look) => lookTitle(translate, look),
  };
}

const title = (entry: MenuEntry) => lookTitle(translate, entry.look);

/** The entries around "New folder" and what follows the core's commands, as text. */
function shape(menu: CommandMenuKind, state: MenuState): readonly unknown[] {
  return menuEntries(menu, state, () => []).map((entry) =>
    entry.kind === "command" ? title(entry) : { [title(entry)]: entry.children.map(title) },
  );
}

const NEW = (...titles: string[]) => ({ New: titles });

describe("the category New in menus (ADR-0061 decision 5)", () => {
  it("leaves New folder an ordinary entry while it is alone in its category", () => {
    const entries = shape("file", menuState());
    expect(entries).toContain("New folder");
    expect(entries.every((entry) => typeof entry === "string")).toBe(true);
  });

  it("lists a submenu at New folder's place with two commands, by their short titles", () => {
    const alone = shape("file", menuState());
    const both = shape("file", menuState({ plugins: [TEXT] }));
    expect(both).toEqual(alone.map((entry) => (entry === "New folder" ? NEW("Folder", "Text file") : entry)));
  });

  it("sorts three commands by the titles they have in the submenu", () => {
    expect(shape("file", menuState({ plugins: [TEXT, LINK] }))).toContainEqual(
      NEW("Folder", "Link", "Text file"),
    );
  });

  it("shows the whole title of a command left alone, and keeps a disabled New folder in the submenu", () => {
    expect(shape("file", menuState({ plugins: [TEXT], disabled: [TEXT_ID] }))).toContain("New folder");
    expect(shape("file", menuState({ plugins: [TEXT], disabled: ["folder.create"] }))).toContainEqual(
      NEW("Folder", "Text file"),
    );
  });

  it("shows whole titles in flat lists, without the category before them", () => {
    const [text] = pluginCommands([plugin([TEXT])]);
    const folder = CORE_COMMANDS.find((each) => each.id === "folder.create");
    expect(groupedTitle(translate, folder, "x")).toBe("New folder");
    expect(groupedTitle(translate, text, "x")).toBe("New text file");
  });

  it("leaves a variant's title whole in the submenu, as the short title is that of the command's own", () => {
    const toggled = { ...TEXT, variants: [{ when: "layout == dual", title: "New note" }] };
    const [registered] = pluginCommands([plugin([toggled])]);
    expect(commandLook(registered, "x").short).toEqual({ titleKey: "editor.text", title: "Text file" });
    expect(commandLook(registered, "x", () => "dual").short).toBeUndefined();
  });

  it("has no group without the module", () => {
    const bare = CORE_COMMANDS.map(({ group: _group, ...each }): Command<CoreCommandContext> => each);
    const flat = inCategories(bare, []);
    expect(flat.every((each) => each.group === undefined)).toBe(true);
  });
});

/** The action bar: its buttons as ids, a category as `[title]`. */
function bar(state: MenuState): readonly string[] {
  return actionBarItems(state).map((item) =>
    item.kind === "command"
      ? item.commandId
      : item.kind === "group"
        ? `[${lookTitle(translate, item.group.look)}]`
        : "more",
  );
}

describe("the category New on the phone's action bar", () => {
  it("has New folder's button as it was while it is alone", () => {
    expect(bar(menuState()).slice(0, 3)).toEqual(["folder.create", "selection.all", "view.sortMenu"]);
    expect(barCategory("group:new", menuState())).toBeUndefined();
  });

  it("has New in its place with two or more, which opens the list New", () => {
    const state = menuState({ plugins: [TEXT, LINK] });
    expect(bar(state).slice(0, 3)).toEqual(["[New]", "selection.all", "view.sortMenu"]);
    expect(bar(state)).toHaveLength(bar(menuState()).length);
    expect(barMenu("menu:group:new")).toBe("group:new");
    expect(shape("group:new", state)).toEqual(["Folder", "Link", "Text file"]);
    // Nothing shows twice: More lists none of them.
    expect(shape("more", state)).not.toContain("New text file");
    expect(shape("more", state).every((entry) => typeof entry === "string")).toBe(true);
  });

  it("keeps a command the user put in the list at its own place", () => {
    const order = { ...DEFAULT_ACTION_BAR_ORDER, browsing: [...DEFAULT_ACTION_BAR_ORDER.browsing, TEXT_ID] };
    expect(bar(menuState({ plugins: [TEXT], order }))[0]).toBe("folder.create");
    expect(shape("group:new", menuState({ plugins: [TEXT, LINK], order }))).toEqual(["Folder", "Link"]);
    expect(shape("more", menuState({ plugins: [TEXT, LINK], order }))).toContain("New text file");
  });

  it("stands where the stored order has New folder, the submenu in More when it is there", () => {
    const stored = {
      browsing: ["selection.all", "view.refresh", "view.sortMenu", "clipboard.copy"],
      selection: [],
    };
    const moved = decodeActionBarOrder({
      ...stored,
      browsing: [...stored.browsing, "folder.create"],
    });
    const state = menuState({ plugins: [TEXT], order: moved });
    expect(bar(state)).not.toContain("[New]");
    expect(shape("more", state)).toContainEqual(NEW("Folder", "Text file"));
    expect(shape("more", state)).not.toContain("New text file");
    expect(encodeActionBarOrder(moved).browsing).toEqual(moved.browsing);
    expect(moved.browsing.indexOf("folder.create")).toBe(4);
  });
});
