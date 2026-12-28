// @vitest-environment happy-dom
import type { TextSpanDto } from "@fdash-app/contracts";
import { afterEach, beforeEach, describe, expect, it } from "vitest";
import { TextLines } from "./text-lines.ts";
import { TextSelected } from "./text-selected.ts";

const span = (from: number, to: number, block = 1): TextSpanDto => ({
  from: { block, line: 0, unit: from },
  to: { block, line: 0, unit: to },
});

describe("TextSelected", () => {
  let lines: TextLines;
  let selected: TextSelected;

  const load = (...ids: number[]) =>
    lines.show(
      ids.map((id) => ({ id, before: null })),
      () => "some words\n\u0002",
    );
  const select = (from: number, to: number) => {
    const range = lines.rangeOf(span(from, to));
    if (range === undefined) throw new Error("This is not loaded");
    document.getSelection()?.removeAllRanges();
    document.getSelection()?.addRange(range);
  };
  const seen = () => String(document.getSelection());

  beforeEach(() => {
    lines = new TextLines();
    document.body.append(lines.root);
    load(1);
    selected = new TextSelected(lines);
  });
  afterEach(() => {
    document.getSelection()?.removeAllRanges();
    document.body.replaceChildren();
  });

  it("tells once what the user selected, and once that it is gone", () => {
    expect(selected.news()).toBeUndefined();
    select(0, 4);
    expect(selected.news()).toEqual(span(0, 4));
    expect(selected.news()).toBeUndefined();
    document.getSelection()?.removeAllRanges();
    expect(selected.news()).toBeNull();
    expect(selected.news()).toBeUndefined();
  });

  it("selects in the document what the logic says, and does not tell it back", () => {
    selected.show(span(5, 10), false);
    expect(seen()).toBe("words");
    expect(selected.news()).toBeUndefined();
    selected.show(null, false);
    expect(seen()).toBe("");
    expect(selected.news()).toBeUndefined();
  });

  it("leaves alone what the user selected when the logic says the same", () => {
    select(0, 4);
    const told = selected.news() ?? null;
    const range = document.getSelection()?.getRangeAt(0);
    selected.show(told, false);
    expect(document.getSelection()?.getRangeAt(0)).toBe(range);
  });

  it("selects again when the lines were made anew", () => {
    selected.show(span(5, 10), false);
    load(2);
    selected.show(span(5, 10, 2), true);
    expect(seen()).toBe("words");
    expect(selected.news()).toBeUndefined();
  });

  it("leaves what the browser selected when the logic says that it stands for more, until the lines are made anew", () => {
    select(0, 4);
    const range = document.getSelection()?.getRangeAt(0);
    selected.keep(() => selected.show(span(0, 10), false));
    expect(document.getSelection()?.getRangeAt(0)).toBe(range);
    expect(selected.news()).toBeUndefined();
    selected.show(span(0, 10), true);
    expect(seen()).toBe("some words");
  });

  it("does not take for news what the browser selected when the logic had selected as much before", () => {
    selected.show(span(0, 11), false);
    select(0, 10);
    selected.keep(() => selected.show(span(0, 11), false));
    expect(selected.news()).toBeUndefined();
    select(0, 4);
    expect(selected.news()).toEqual(span(0, 4));
  });

  it("does nothing for text that is not loaded", () => {
    selected.show(span(5, 10, 7), false);
    expect(seen()).toBe("");
  });
});
