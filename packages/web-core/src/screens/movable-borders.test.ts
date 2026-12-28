import type { ScreenElement } from "@fdash-app/contracts";
import { describe, expect, it } from "vitest";
import { areaOf, heightsIn } from "./arrangement.ts";
import { afterMove, movedWith, type Sizes, sizesWith } from "./movable-borders.ts";
import type { SizedPart } from "./row-room.ts";

const part = (id: string, shares: number, least = 5): SizedPart => ({ id, size: { shares, least }, least });
const place = (id: string, at: number, value?: number) => ({ id, at, value });
const all = ({ sizes }: Sizes) => Object.fromEntries([...sizes].map(([id, size]) => [id, Math.round(size)]));
const borderOf = (sizes: Sizes, id: string) => {
  const border = sizes.borders.find((one) => one.id === id);
  if (border === undefined) throw new Error(`no border ${id}`);
  return border;
};

describe("moving a border", () => {
  const parts = [part("a", 1), part("b", 1), part("c", 2)];
  const before = sizesWith(parts, [place("s", 1), place("t", 2)], 80, {});

  it("takes from one neighbour for the other, and leaves all others", () => {
    const after = afterMove(before, borderOf(before, "s"), 75);
    expect(all(after)).toEqual({ a: 30, b: 10, c: 40 });
  });

  it("says where the borders are, so that the same sizes come of it again, in any width", () => {
    const after = afterMove(before, borderOf(before, "s"), 75);
    const moved = Object.fromEntries(
      movedWith(after, borderOf(after, "s")).map(({ id, ratio }) => [id, ratio]),
    );
    expect(all(sizesWith(parts, [place("s", 1), place("t", 2)], 80, moved))).toEqual(all(after));
    expect(all(sizesWith(parts, [place("s", 1), place("t", 2)], 160, moved))).toEqual({
      a: 60,
      b: 20,
      c: 80,
    });
  });

  it("stops at the least of a part", () => {
    expect(all(afterMove(before, borderOf(before, "s"), 1))).toEqual({ a: 5, b: 35, c: 40 });
    expect(all(afterMove(before, borderOf(before, "s"), 99))).toEqual({ a: 35, b: 5, c: 40 });
  });

  it("stands where the plugin wants it, until the user moves it, and the next border keeps its place", () => {
    const places = [place("s", 1, 75), place("t", 2)];
    expect(all(sizesWith(parts, places, 80, {}))).toEqual({ a: 40, b: 13, c: 27 });
    expect(all(sizesWith(parts, places, 80, { s: 50 }))).toEqual({ a: 20, b: 20, c: 40 });
  });
});

describe("a splitter in a column", () => {
  const blocksOf = (children: string[], ...elements: ScreenElement[]) => {
    const root: ScreenElement = { type: "screen", id: "root", children };
    const screen = {
      version: 1,
      elements: new Map([root, ...elements].map((one) => [one.id, one])),
      rows: new Map(),
    };
    const { blocks } = areaOf(screen, children, "area");
    return { blocks, ...heightsIn(screen, blocks) };
  };
  const text: ScreenElement = { type: "text", id: "text", text: "text" };
  const column = (id: string): ScreenElement => ({ type: "column", id, children: ["text"] });

  it("makes the parts beside it share the height, whatever is in them", () => {
    const { blocks, parts, borders } = blocksOf(
      ["a", "s", "b"],
      text,
      column("a"),
      { type: "splitter", id: "s" },
      column("b"),
    );
    expect(blocks).toEqual([
      { kind: "one", id: "a", fills: true },
      { kind: "splitter", id: "s" },
      { kind: "one", id: "b", fills: true },
    ]);
    expect(parts.map(({ id, least }) => [id, least])).toEqual([
      ["a", 6],
      ["b", 6],
    ]);
    expect(borders).toEqual([{ id: "s", at: 1, value: undefined, beginning: undefined }]);
  });

  it("makes the column around it take the height that is left, but not a row", () => {
    const parts = [text, column("a"), { type: "splitter", id: "s" } as const, column("b")];
    const around = (type: "row" | "column"): ScreenElement => ({
      type,
      id: "all",
      children: ["a", "s", "b"],
    });
    expect(blocksOf(["all"], around("column"), ...parts).blocks).toEqual([
      { kind: "one", id: "all", fills: true },
    ]);
    expect(blocksOf(["all"], around("row"), ...parts).blocks).toEqual([
      { kind: "one", id: "all", fills: false },
    ]);
  });

  it("is not there beside something that has no height to give", () => {
    const { blocks, borders } = blocksOf(["a", "s", "text"], text, column("a"), {
      type: "splitter",
      id: "s",
    });
    expect(blocks).toEqual([
      { kind: "one", id: "a", fills: false },
      { kind: "one", id: "text", fills: false },
    ]);
    expect(borders).toEqual([]);
  });
});
