import type { Row } from "@fdash-app/web-core";
import { describe, expect, it } from "vitest";
import { type RowTexts, rowDescription } from "./row-description.ts";

const texts: RowTexts = {
  removable: "removable disk",
  readOnly: "read-only",
  parent: "Parent folder",
  link: (to) => (to === undefined ? "link" : `link to a ${to}`),
  hidden: "hidden",
  shortcut: "shortcut to a folder",
  folder: (count, formatted) => (count === undefined ? "Folder" : `Folder, ${formatted} items`),
};

const row = (overrides: Partial<Row>): Row => ({
  name: { bytes: "eA==" },
  displayName: "x",
  kind: "file",
  mtimeMs: 0,
  isHidden: false,
  path: { rootId: "r", segments: [] },
  readOnly: false,
  ...overrides,
});

describe("rowDescription (m6-accessibility item 11)", () => {
  it("says of a shortcut to a folder what it is", () => {
    const cells = { size: "1 KB", modified: "2027-01-01", count: "" };
    const shortcut = { rootId: "r", segments: [] };
    expect(rowDescription(row({ shortcut }), cells, texts)).toBe("shortcut to a folder, 1 KB, 2027-01-01");
  });

  it("reads a file's size and date after its name", () => {
    expect(rowDescription(row({}), { size: "1.2 KB", modified: "2026-12-23 10:00", count: "" }, texts)).toBe(
      "1.2 KB, 2026-12-23 10:00",
    );
  });

  it("reads a folder with its item count, or without it when unknown", () => {
    const cells = { size: "", modified: "2026-12-23 10:00", count: "3" };
    expect(rowDescription(row({ kind: "directory", childCount: 3 }), cells, texts)).toBe(
      "Folder, 3 items, 2026-12-23 10:00",
    );
    expect(rowDescription(row({ kind: "directory" }), { ...cells, count: "" }, texts)).toBe(
      "Folder, 2026-12-23 10:00",
    );
  });

  it("says that a hidden item is hidden", () => {
    const cells = { size: "1.2 KB", modified: "", count: "" };
    expect(rowDescription(row({ isHidden: true }), cells, texts)).toBe("hidden, 1.2 KB");
  });

  it("starts a read-only root with read-only and is empty without anything to read", () => {
    expect(
      rowDescription(row({ kind: "root", readOnly: true }), { size: "", modified: "", count: "" }, texts),
    ).toBe("read-only");
    expect(rowDescription(row({ kind: "root" }), { size: "", modified: "", count: "" }, texts)).toBe("");
  });
});
