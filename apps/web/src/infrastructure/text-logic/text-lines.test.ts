// @vitest-environment happy-dom
import { afterEach, expect, test } from "vitest";
import { TextLines } from "./text-lines.ts";

/** Two blocks as the text logic gives them: the second line of the second one goes on with a line of the file. */
const BLOCKS = new Map([
  [1, "one\n\u0002two\n\u0002"],
  [2, "three\n\u0002\u0003four\u0002"],
  [3, "zero\n\u0002"],
]);
const linesOf = (id: number) => BLOCKS.get(id) ?? "";

function shown(...ids: number[]): TextLines {
  const lines = new TextLines();
  document.body.append(lines.root);
  lines.show(
    ids.map((id) => ({ id, before: null })),
    linesOf,
  );
  return lines;
}

afterEach(() => {
  document.getSelection()?.removeAllRanges();
  document.body.replaceChildren();
});

test("the marks between lines are not part of the text", () => {
  expect(shown(1, 2).root.textContent).toBe("one\ntwo\nthree\nfour");
});

test("blocks come and go around those that stay", () => {
  const lines = shown(1, 2);
  const kept = lines.root.firstElementChild;
  const asked: number[] = [];
  const show = (...ids: number[]) =>
    lines.show(
      ids.map((id) => ({ id, before: null })),
      (id) => {
        asked.push(id);
        return linesOf(id);
      },
    );
  expect(show(3, 1)).toBe(true);
  expect(lines.root.textContent).toBe("zero\none\ntwo\n");
  expect(lines.root.children[1]).toBe(kept);
  expect(asked).toEqual([3]);
  expect(show(3, 1)).toBe(false);
});

test("a range of the document is places in the lines, and back", () => {
  const lines = shown(1, 2);
  const places = { from: { block: 1, line: 1, unit: 1 }, to: { block: 2, line: 0, unit: 3 } };
  const range = lines.rangeOf(places);
  expect(String(range)).toBe("wo\nthr");
  if (range !== undefined) document.getSelection()?.addRange(range);
  expect(lines.selected()).toEqual(places);
});

test.each([
  { end: "a line of the file", block: 1, line: 0, unit: 4, next: { block: 1, line: 1, unit: 0 } },
  { end: "a block", block: 1, line: 1, unit: 4, next: { block: 2, line: 0, unit: 0 } },
  { end: "a part of a long line", block: 3, line: 0, unit: 4, next: { block: 3, line: 1, unit: 0 } },
  { end: "a line, before its break", block: 1, line: 1, unit: 3, next: { block: 1, line: 1, unit: 3 } },
])("the end of $end is named as the logic does", ({ next, end, ...to }) => {
  const lines = new TextLines();
  document.body.append(lines.root);
  const text = new Map([...BLOCKS, [3, "four\u0002\u0003five\u0002"]]);
  lines.show(
    [1, 2, 3].map((id) => ({ id, before: null })),
    (id) => text.get(id) ?? "",
  );
  const range = lines.rangeOf({ from: { block: 1, line: 0, unit: 1 }, to });
  if (range !== undefined) document.getSelection()?.addRange(range);
  expect(lines.selected()?.to).toEqual(next);
});

test("a selection of all of the page ends with the text", () => {
  const lines = shown(1, 2);
  document.getSelection()?.selectAllChildren(document.body);
  expect(lines.selected()).toEqual({
    from: { block: 1, line: 0, unit: 0 },
    to: { block: 2, line: 1, unit: 4 },
  });
});

test("all is selected with or without the line break at its end", () => {
  const lines = shown(1, 3);
  const select = (fromUnit: number, line: number, toUnit: number) => {
    const range = lines.rangeOf({
      from: { block: 1, line: 0, unit: fromUnit },
      to: { block: line === 0 ? 3 : 1, line, unit: toUnit },
    });
    document.getSelection()?.removeAllRanges();
    if (range !== undefined) document.getSelection()?.addRange(range);
  };
  expect(lines.isAllSelected()).toBe(false);
  select(0, 0, 5);
  expect(lines.isAllSelected()).toBe(true);
  select(0, 0, 4);
  expect(lines.isAllSelected()).toBe(true);
  select(0, 0, 3);
  expect(lines.isAllSelected()).toBe(false);
  select(1, 0, 5);
  expect(lines.isAllSelected()).toBe(false);
  select(0, 1, 3);
  expect(lines.isAllSelected()).toBe(false);
});

test("places that are not loaded are nowhere", () => {
  const lines = shown(1);
  expect(
    lines.rangeOf({ from: { block: 1, line: 0, unit: 0 }, to: { block: 2, line: 0, unit: 1 } }),
  ).toBeUndefined();
  expect(lines.topOf({ block: 2, line: 0, unit: 0 })).toBeUndefined();
});
