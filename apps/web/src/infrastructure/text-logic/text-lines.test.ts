// @vitest-environment happy-dom
import { afterEach, expect, test } from "vitest";
import { TextLines } from "./text-lines.ts";

/** Two blocks as the shared logic gives them: the second line of the second one goes on with a line of the file. */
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
    ids.map((id) => [id, null] as const),
    linesOf,
  );
  return lines;
}

afterEach(() => document.body.replaceChildren());

test("the marks between lines are not part of the text", () => {
  expect(shown(1, 2).root.textContent).toBe("one\ntwo\nthree\nfour");
});

test("blocks come and go around those that stay", () => {
  const lines = shown(1, 2);
  const kept = lines.root.firstElementChild;
  const asked: number[] = [];
  const show = (...ids: number[]) =>
    lines.show(
      ids.map((id) => [id, null] as const),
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
  const places = [1, 1, 1, 2, 0, 3] as const;
  const range = lines.rangeOf(places);
  expect(String(range)).toBe("wo\nthr");
  if (range !== undefined) document.getSelection()?.addRange(range);
  expect(lines.selected()).toEqual(places);
});

test("a selection of all of the page ends with the text", () => {
  const lines = shown(1, 2);
  document.getSelection()?.selectAllChildren(document.body);
  expect(lines.selected()).toEqual([1, 0, 0, 2, 1, 4]);
});

test("places that are not loaded are nowhere", () => {
  const lines = shown(1);
  expect(lines.rangeOf([1, 0, 0, 2, 0, 1])).toBeUndefined();
  expect(lines.topOf([2, 0, 0])).toBeUndefined();
});
