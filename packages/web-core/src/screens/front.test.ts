import type { ScreenElement } from "@fdash-app/contracts";
import { describe, expect, it } from "vitest";
import type { ScreenDescription } from "./description.ts";
import { frontOf, panelInFront } from "./front.ts";

const panel = (id: string): ScreenElement => ({ type: "panel", id, label: id, children: [] });
const root = (...children: string[]): ScreenElement => ({ type: "screen", id: "root", children });

/** What Escape closes. */
function closed(...elements: readonly ScreenElement[]): string | undefined {
  const screen: ScreenDescription = {
    version: 1,
    rows: new Map(),
    elements: new Map(elements.map((element) => [element.id, element])),
  };
  return panelInFront(screen, frontOf(screen, { widthInRem: 60, folded: new Map() }));
}

describe("the panel that Escape closes", () => {
  it("is the last one of two, and none where there is none", () => {
    expect(closed(root("find", "line"), panel("line"), panel("find"))).toBe("line");
    expect(closed(root())).toBeUndefined();
  });

  it("is none that a dialog covers, but one in it", () => {
    const dialog = (...children: string[]): ScreenElement => ({
      type: "dialog",
      id: "ask",
      title: "Ask",
      children,
    });
    expect(closed(root("find", "ask"), panel("find"), dialog())).toBeUndefined();
    expect(closed(root("find", "ask"), panel("find"), panel("more"), dialog("more"))).toBe("more");
  });

  it("is none that details lie over, but one in them", () => {
    const details = (...children: string[]): ScreenElement => ({
      type: "details",
      id: "about",
      record: "a",
      title: "About",
      children,
      open: true,
    });
    expect(closed(root("find", "about"), panel("find"), details())).toBeUndefined();
    expect(closed(root("find", "about"), panel("find"), panel("more"), details("more"))).toBe("more");
  });
});
