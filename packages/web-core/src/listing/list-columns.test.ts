import { describe, expect, it } from "vitest";
import { LIST_COLUMN_REM, type ListColumnId, listColumns } from "./list-columns.ts";

const { name, ext, size, mtime, extra, around } = LIST_COLUMN_REM;

/** The width that the Name and these columns need. */
const needed = (...widths: number[]) => widths.reduce((sum, one) => sum + one, around + name);
const ids = (width: number | undefined, sortedBy: "name" | ListColumnId = "name", extras = 0) =>
  listColumns(width, sortedBy, extras).map((column) => column.id);

describe("listColumns", () => {
  it("has every column before the list was measured", () => {
    expect(ids(undefined, "name", 2)).toEqual(["ext", "size", "mtime", "extra", "extra"]);
  });

  it("lets Ext leave first, then Modified, then Size", () => {
    const all = needed(ext, size, mtime);
    expect(ids(all)).toEqual(["ext", "size", "mtime"]);
    expect(ids(all - 0.1)).toEqual(["size", "mtime"]);
    expect(ids(needed(size, mtime) - 0.1)).toEqual(["size"]);
    expect(ids(needed(size))).toEqual(["size"]);
    expect(ids(needed(size) - 0.1)).toEqual([]);
    expect(ids(3)).toEqual([]);
  });

  it("lets the plugins' columns leave after Ext and before Modified, from the last one", () => {
    const all = needed(ext, size, mtime, extra, extra);
    expect(ids(all, "name", 2)).toEqual(["ext", "size", "mtime", "extra", "extra"]);
    expect(ids(all - 0.1, "name", 2)).toEqual(["size", "mtime", "extra", "extra"]);
    expect(ids(needed(size, mtime, extra, extra) - 0.1, "name", 2)).toEqual(["size", "mtime", "extra"]);
    expect(ids(needed(size, mtime, extra) - 0.1, "name", 2)).toEqual(["size", "mtime"]);
  });

  it.each([
    ["ext", ext],
    ["size", size],
    ["mtime", mtime],
  ] as const)("keeps %s, the column the list is sorted by, longest", (sortedBy, width) => {
    expect(ids(needed(width), sortedBy, 1)).toEqual([sortedBy]);
    expect(ids(needed(width) - 0.1, sortedBy, 1)).toEqual([]);
  });

  it("brings no narrower column before the sorted one, so they return in the order they left", () => {
    // Size alone would fit, the date the list is sorted by does not.
    expect(ids(needed(mtime) - 0.1, "mtime")).toEqual([]);
  });

  it("only adds columns as the list gets wider, whatever it is sorted by", () => {
    for (const sortedBy of ["name", "ext", "size", "mtime"] as const) {
      let before: ListColumnId[] = [];
      for (let width = 0; width <= 70; width += 0.25) {
        const now = ids(width, sortedBy, 2);
        expect(now.length).toBeGreaterThanOrEqual(before.length);
        for (const id of before) expect(now).toContain(id);
        before = now;
      }
      expect(before).toHaveLength(5);
    }
  });
});
