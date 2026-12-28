import { describe, expect, it } from "vitest";
import {
  layoutCommandIds,
  listedLayout,
  type MenuLayout,
  type MenuSubmenu,
  withPart,
} from "./menu-layout.ts";

const submenu = (...ids: readonly string[]): MenuSubmenu => ({
  id: "sub",
  titleKey: "sub",
  icon: "category",
  items: ids.map((commandId) => ({ commandId, titleKey: `short.${commandId}` })),
});

const MENU: MenuLayout = [["a", submenu("b", "c")], ["d"]];

describe("a menu's layout", () => {
  it("takes an entry before or after a command, in its group", () => {
    expect(withPart(MENU, "x", { before: "d" })).toEqual([MENU[0], ["x", "d"]]);
    expect(withPart(MENU, "x", { after: "d" })).toEqual([MENU[0], ["d", "x"]]);
    // Beside a command in a submenu means beside the submenu.
    expect(withPart(MENU, "x", { after: "b" })).toEqual([["a", submenu("b", "c"), "x"], ["d"]]);
    expect(layoutCommandIds(withPart(MENU, submenu("x", "y"), { after: "a" }))).toEqual([
      "a",
      "x",
      "y",
      "b",
      "c",
      "d",
    ]);
  });

  it("puts an entry at the end when the command it names is not there", () => {
    expect(withPart(MENU, "x", { before: "gone" })).toEqual([MENU[0], ["d", "x"]]);
  });

  it("keeps what is listed: a submenu of one command is the command, an empty one is gone", () => {
    const listed = (...ids: readonly string[]) => listedLayout(MENU, (id) => ids.includes(id));
    expect(listed("a", "b", "c", "d")).toEqual(MENU);
    expect(listed("a", "c")).toEqual([["a", "c"], []]);
    expect(listed("d")).toEqual([[], ["d"]]);
  });
});
