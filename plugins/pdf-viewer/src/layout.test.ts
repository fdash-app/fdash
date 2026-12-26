import { describe, expect, it } from "vitest";
import {
  FIT_WIDTH,
  middleAfter,
  pageInView,
  percent,
  placeAfter,
  savedView,
  scaleOf,
  stepZoom,
} from "./layout.ts";

describe("layout", () => {
  it("fits the page width, up to twice the page's size", () => {
    expect(scaleOf(FIT_WIDTH, 600, 900)).toBe(1.5);
    expect(scaleOf(FIT_WIDTH, 300, 1200)).toBe(2);
    expect(scaleOf(FIT_WIDTH, 600, 300)).toBe(0.5);
    expect(scaleOf(FIT_WIDTH, 0, 300)).toBe(1);
    expect(scaleOf({ kind: "scale", scale: 3 }, 600, 900)).toBe(3);
  });

  it("steps through the zoom levels from any scale", () => {
    expect(stepZoom(1, "in")).toEqual({ kind: "scale", scale: 1.25 });
    expect(stepZoom(1.4, "out")).toEqual({ kind: "scale", scale: 1.25 });
    expect(stepZoom(4, "in")).toEqual({ kind: "scale", scale: 4 });
    expect(stepZoom(0.25, "out")).toEqual({ kind: "scale", scale: 0.25 });
  });

  it("names the page that fills most of the view", () => {
    const tops = [0, 800, 1600];
    expect(pageInView(tops, 0, 600)).toBe(0);
    expect(pageInView(tops, 700, 600)).toBe(1);
    expect(pageInView(tops, 1500, 600)).toBe(2);
    expect(pageInView([], 0, 600)).toBe(0);
    expect(percent(1.25)).toBe("125 %");
  });

  it("keeps the part of a page at the top of the view when the page moves or grows", () => {
    // Into the page: the same part of it.
    expect(placeAfter(150, { top: 100, height: 200 }, { top: 300, height: 400 })).toBe(400);
    // The page begins further down: the distance to it stays.
    expect(placeAfter(90, { top: 100, height: 200 }, { top: 300, height: 400 })).toBe(290);
    expect(placeAfter(0, { top: 0, height: 0 }, { top: 0, height: 400 })).toBe(0);
  });

  it("reads a saved view back, and starts fitted on page one for anything else", () => {
    const zoom = { kind: "scale", scale: 1.5 } as const;
    expect(savedView({ page: 4, zoom })).toEqual({ page: 4, zoom });
    expect(savedView({ page: 4, zoom: FIT_WIDTH })).toEqual({ page: 4, zoom: FIT_WIDTH });
    for (const state of [undefined, null, "x", [], { page: -1, zoom: { kind: "scale", scale: 900 } }]) {
      expect(savedView(state)).toEqual({ page: 0, zoom: FIT_WIDTH });
    }
  });
});

describe("the place to the side after a zoom", () => {
  it("keeps the middle of the view on the same part of the page", () => {
    // It fitted the view, and is twice as wide now.
    expect(middleAfter(0, 400, { left: 10, width: 380 }, { left: 10, width: 760 })).toBe(190);
    expect(middleAfter(300, 400, { left: 10, width: 1000 }, { left: 10, width: 2000 })).toBe(790);
    expect(middleAfter(190, 400, { left: 10, width: 760 }, { left: 100, width: 200 })).toBe(0);
  });
});
