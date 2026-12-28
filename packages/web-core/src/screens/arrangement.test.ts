import type { ScreenElement } from "@fdash-app/contracts";
import { describe, expect, it } from "vitest";
import { arranged } from "./arrangement.ts";
import type { ScreenDescription } from "./description.ts";
import { frontOf } from "./front.ts";
import { shortcutAct } from "./shortcuts.ts";
import { standing } from "./standing.ts";

const button = (id: string, more: object = {}): ScreenElement => ({ type: "button", id, label: id, ...more });
const field = (id: string, more: object = {}): ScreenElement => ({
  ...{ type: "textField", id, label: id, value: "" },
  ...more,
});
const holder = (type: "bar" | "menu", id: string, ...children: string[]): ScreenElement => ({
  type,
  id,
  children,
});
const described = (...elements: readonly ScreenElement[]): ScreenDescription => ({
  version: 1,
  rows: new Map(),
  elements: new Map(elements.map((element) => [element.id, element])),
});
const ROOM = { widthInRem: 60, folded: new Map() };

describe("the header of a screen", () => {
  const root = (header?: string): ScreenElement => ({
    ...{ type: "screen", id: "root", children: ["go"] },
    ...(header === undefined ? {} : { header }),
  });

  it("is there only when it is written and something is in it", () => {
    expect(arranged(described(root(), button("go"))).header).toBeUndefined();
    expect(arranged(described(root("top"), button("go"), holder("bar", "top"))).header).toBeUndefined();
    const written = described(root("top"), button("go"), holder("bar", "top", "find"), button("find"));
    expect(arranged(written).header).toBe("top");
  });

  it("is in front before the rest of the screen, and stands in every room", () => {
    const screen = described(
      root("top"),
      ...[button("go"), holder("bar", "top", "tools"), holder("menu", "tools", "find"), button("find")],
      ...[holder("bar", "row", "again"), button("again")],
    );
    expect([...frontOf(screen, ROOM).ids]).toEqual(["top", "tools", "find", "go"]);
    // A row makes the screen one that is placed by its room.
    const row: ScreenElement = { type: "row", id: "row", children: ["go"] };
    const placed = standing(described(...screen.elements.values(), row), { rem: 20, unit: 1.5 }).screen;
    expect(["top", "tools", "find"].every((id) => placed.elements.has(id))).toBe(true);
  });
});

describe("the shortcut of a button that opens a part", () => {
  const act = (isOpen: boolean) => {
    const screen = described(
      { type: "screen", id: "root", children: ["find", "bar"] },
      button("find", { shortcut: "find", open: isOpen }),
      holder("bar", "bar", ...(isOpen ? ["words"] : [])),
      ...(isOpen ? [field("words", { shortcut: "find" })] : []),
    );
    const place = { screen, front: frontOf(screen, ROOM), screenId: "s", keymap: { shortcutFor: () => "" } };
    return shortcutAct(place, "find");
  };

  it("opens it first, then goes into its field, and does not close it", () => {
    expect(act(false)).toEqual({ do: "press", id: "find" });
    expect(act(true)).toEqual({ do: "goTo", id: "words" });
  });
});
