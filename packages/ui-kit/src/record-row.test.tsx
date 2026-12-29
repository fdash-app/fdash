// @vitest-environment happy-dom
import { cleanup, render, screen } from "@testing-library/react";
import { afterEach, describe, expect, it } from "vitest";
import { RecordTableRow } from "./record-row.tsx";
import type { RecordColumn } from "./record-types.ts";

afterEach(cleanup);

const column = (id: string, more: Partial<RecordColumn> = {}): RecordColumn => ({
  ...{ id, title: id, width: "usual", least: 5, away: undefined },
  ...more,
});
const ignore = () => undefined;

/** A row with a number, a title and, on the second line under the title, a file. */
function show(edited?: string, level?: number) {
  render(
    <RecordTableRow
      id="row"
      row={{
        id: "a",
        cells: [{ text: "1" }, { text: "Morning" }, { text: "track01.mp3" }],
        heading: false,
        hasActions: false,
        ...(level === undefined ? {} : { level }),
      }}
      index={0}
      top={0}
      columns={[column("Number", { numeric: true }), column("Title"), column("File", { away: "below" })]}
      belowFrom={1}
      parts={{ ticks: false, actions: false, pictures: undefined }}
      isTree={level !== undefined}
      cursor="active"
      cursorColumn="Title"
      strings={{ tick: "Tick", collapse: "Collapse", expand: "Expand", actions: "Actions", was: String }}
      editor={edited === undefined ? undefined : { column: edited, field: <input aria-label={edited} /> }}
      resting={false}
      onPress={ignore}
      onOpen={ignore}
      onTick={ignore}
      onFold={ignore}
      onMenu={ignore}
    />,
  );
}

describe("the second line of a row", () => {
  it("stands under the title", () => {
    show();
    expect(screen.queryByRole("gridcell", { name: "track01.mp3" })).not.toBeNull();
  });

  it("gives way to the field over the cell it stands in", () => {
    show("Title");
    expect(screen.getByRole("textbox", { name: "Title" })).toBeDefined();
    expect(screen.queryByRole("gridcell", { name: "track01.mp3" })).toBeNull();
  });

  it("stays while a cell beside it is edited", () => {
    show("Number");
    expect(screen.queryByRole("gridcell", { name: "track01.mp3" })).not.toBeNull();
  });
});

it("says how deep a row of a tree is, and ends its indent where names still have room", () => {
  show(undefined, 30);
  const row = screen.getByRole("row");
  expect(row.getAttribute("aria-level")).toBe("31");
  expect(row.outerHTML).toContain("--level: 8");
});
