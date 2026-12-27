// @vitest-environment happy-dom
import type { TextSpotDto } from "@fdash-app/contracts";
import { beforeEach, describe, expect, it } from "vitest";
import { TextAnchor } from "./text-anchor.ts";

const ROW = 10;
const TOP = 100;

/** Rows of ten pixels in a scroller that begins at 100, each one with a line; `rows` is what is loaded. */
class Rows {
  readonly scroller = document.createElement("div");
  rows: number[] = [];

  constructor() {
    this.scroller.getBoundingClientRect = () => new DOMRect(0, TOP, 100, 50);
  }

  rowAt = (y: number): TextSpotDto | undefined => {
    const line = this.rows[Math.floor((y - TOP + this.scroller.scrollTop) / ROW)];
    return line === undefined ? undefined : { block: 1, line, unit: 0 };
  };

  topOf = ({ line }: TextSpotDto): number | undefined => {
    const index = this.rows.indexOf(line);
    return index < 0 ? undefined : TOP + index * ROW - this.scroller.scrollTop;
  };
}

const from = (first: number, last: number) =>
  Array.from({ length: last - first + 1 }, (_, index) => first + index);

describe("TextAnchor", () => {
  let text: Rows;
  let anchor: TextAnchor;

  beforeEach(() => {
    text = new Rows();
    text.rows = from(100, 199);
    text.scroller.scrollTop = 53;
    anchor = new TextAnchor(text);
  });

  it("is the row at the top, and how much of it is over the edge", () => {
    expect(anchor.at(text.scroller)).toEqual({
      spot: { block: 1, line: 105, unit: 0 },
      under: -3,
      scrolled: 53,
    });
  });

  it("keeps the same row at the top when text is put over it or taken away there", () => {
    for (const first of [50, 90, 105]) {
      const before = anchor.at(text.scroller);
      text.rows = from(first, 199);
      anchor.keep(text.scroller, before);
      expect(text.scroller.scrollTop).toBe((105 - first) * ROW + 3);
      expect(anchor.at(text.scroller)?.spot.line).toBe(105);
    }
  });

  it("stays the same character until someone scrolls, whatever row it is in now", () => {
    const before = anchor.at(text.scroller);
    text.rows = from(0, 199);
    expect(anchor.at(text.scroller)?.spot).toEqual(before?.spot);
    text.scroller.scrollTop = 1000;
    expect(anchor.at(text.scroller)?.spot.line).toBe(100);
  });

  it("leaves the place alone when its text is gone", () => {
    const before = anchor.at(text.scroller);
    text.rows = from(150, 199);
    anchor.keep(text.scroller, before);
    expect(text.scroller.scrollTop).toBe(53);
  });

  it("comes back to its place after the element was out of the document", () => {
    anchor.at(text.scroller);
    text.scroller.scrollTop = 0;
    anchor.keep(text.scroller, anchor.returned(text.scroller));
    expect(text.scroller.scrollTop).toBe(53);
  });

  it("is nothing in an empty text", () => {
    text.rows = [];
    expect(anchor.at(text.scroller)).toBeUndefined();
    anchor.keep(text.scroller, undefined);
    expect(text.scroller.scrollTop).toBe(53);
  });
});
