// @vitest-environment happy-dom
import { act, cleanup, render, screen, within } from "@testing-library/react";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { FileList, type FileListRow, type ShownColumn } from "./file-list.tsx";
import { rowsOf } from "./test-support/rows-of.ts";
import { UiRoot } from "./ui-root.tsx";

/** The width of every element, in pixels (the root's text is 16 px here). */
let width = 0;
let resize: () => void = () => undefined;

beforeEach(() => {
  vi.spyOn(HTMLElement.prototype, "clientWidth", "get").mockImplementation(() => width);
  vi.stubGlobal(
    "ResizeObserver",
    class {
      readonly #told: () => void;
      constructor(told: () => void) {
        this.#told = told;
      }
      observe(): void {
        const before = resize;
        resize = () => {
          before();
          this.#told();
        };
      }
      disconnect(): void {
        resize = () => undefined;
      }
    },
  );
});
afterEach(() => {
  cleanup();
  vi.restoreAllMocks();
  vi.unstubAllGlobals();
});

const row: FileListRow = {
  id: "a",
  name: "a.mkv",
  ext: "mkv",
  size: "1 B",
  modified: "today",
  kind: "file",
  icon: "file",
  selected: false,
  hidden: false,
};

/** Size leaves below 480 px. */
const columnsAt = (widthInRem: number | undefined): readonly ShownColumn[] =>
  widthInRem !== undefined && widthInRem < 30 ? [] : [{ id: "size", widthInRem: 6 }];

function show(drawnRow = (cell: FileListRow) => cell, columns = columnsAt) {
  render(
    <UiRoot input="fine" theme="light">
      <FileList
        label="Files"
        {...rowsOf([row])}
        drawnRow={drawnRow}
        cursorIndex={0}
        cursorAsked={0}
        active
        columns={{ name: "Name", ext: "Ext", size: "Size", mtime: "Modified" }}
        columnsAt={columns}
        sort={{ key: "name", dir: "asc" }}
        focusToken={0}
        onRowClick={() => undefined}
        onRowOpen={() => undefined}
        onSortClick={() => undefined}
        onFocus={() => undefined}
        onPageSize={() => undefined}
      />
    </UiRoot>,
  );
  return () => within(screen.getByRole("listbox", { name: "Files" })).getByRole("option").textContent;
}

const widen = (to: number) => {
  width = to;
  act(() => resize());
};

describe("the columns of a FileList", () => {
  it("are those of its width when it is first shown, and follow the width", () => {
    width = 320;
    const cells = show();
    expect(cells()).toBe("a.mkv");
    expect(screen.queryByRole("button", { name: "Size" })).toBeNull();
    widen(640);
    expect(cells()).toBe("a.mkv1 B");
    expect(screen.getByRole("button", { name: "Size" })).toBeDefined();
    widen(320);
    expect(cells()).toBe("a.mkv");
  });

  it("draw the rows again only when they change", () => {
    width = 640;
    let drawn = 0;
    show((cell) => {
      drawn += 1;
      return cell;
    });
    const before = drawn;
    widen(700);
    widen(481);
    expect(drawn).toBe(before);
    widen(400);
    expect(drawn).toBeGreaterThan(before);
  });

  it("keep what they had while the list is hidden", () => {
    width = 320;
    const cells = show();
    widen(0);
    expect(cells()).toBe("a.mkv");
  });
});

describe("the name beside the column of extensions", () => {
  const withExt = (widthInRem: number | undefined): readonly ShownColumn[] =>
    widthInRem !== undefined && widthInRem < 30 ? [] : [{ id: "ext", widthInRem: 4 }];

  it("is the shorter one while that column is shown, and the whole one without it", () => {
    width = 640;
    const cells = show((cell) => ({ ...cell, nameBeforeExt: "a" }), withExt);
    expect(cells()).toBe("amkv");
    // The option is still named by the whole name.
    expect(screen.getByRole("option", { name: "a.mkv" })).toBeDefined();
    widen(320);
    expect(cells()).toBe("a.mkv");
  });
});
