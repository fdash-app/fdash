// @vitest-environment happy-dom
import { cleanup, render, screen, within } from "@testing-library/react";
import { afterEach, describe, expect, it } from "vitest";
import { FileList, type FileListRow, type FileListVariant } from "./file-list.tsx";
import { rowsOf } from "./test-support/rows-of.ts";
import { UiRoot } from "./ui-root.tsx";

afterEach(cleanup);

const row: FileListRow = {
  id: "a",
  name: "a.txt",
  ext: "txt",
  size: "1 B",
  modified: "today",
  kind: "file",
  icon: "file",
  selected: false,
  hidden: true,
  leading: () => <span role="img" aria-label="picture" />,
};

function show(variant: FileListVariant, rows: readonly FileListRow[]): void {
  render(
    <UiRoot input="fine" theme="light">
      <FileList
        label="Files"
        variant={variant}
        {...rowsOf(rows)}
        cursorIndex={0}
        cursorAsked={0}
        active
        columns={{ name: "Name", ext: "Ext", size: "Size", mtime: "Modified" }}
        columnsAt={() => []}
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
}

describe.each(["details", "compact"] as const)("a hidden row of a %s list", (variant) => {
  it("draws what stands for its icon pale, and no other row's", () => {
    show(variant, [row, { ...row, id: "b", name: "b.txt", hidden: false }]);
    const pale = (name: string) =>
      within(screen.getByRole("option", { name })).queryByTestId("row-hidden-icon");
    const icon = pale("a.txt");
    expect(icon).not.toBeNull();
    expect(within(icon as HTMLElement).getByRole("img", { name: "picture" })).toBeDefined();
    expect(pale("b.txt")).toBeNull();
  });

  it("keeps the check mark of a selected row in full", () => {
    show(variant, [{ ...row, selected: true }]);
    expect(screen.getByTestId("row-selected-mark")).toBeDefined();
    expect(screen.queryByTestId("row-hidden-icon")).toBeNull();
  });
});
