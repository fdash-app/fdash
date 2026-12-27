import type { FrameLocator, Locator } from "@playwright/test";

/** What the built-in viewers of text have alike: rows under the header, and marks on what "Find" found. */

interface Box {
  readonly left: number;
  readonly top: number;
  readonly right: number;
  readonly bottom: number;
}

interface Mark {
  getBoundingClientRect(): Box;
}

/** The texts marked as the match the reader is at, and as other ones. */
export interface Marks {
  readonly current: readonly string[];
  readonly found: readonly string[];
}

/** A row under the header of a viewer. */
export interface PanelRow {
  readonly row: Locator;
  readonly field: Locator;
  /** What came of it. */
  readonly outcome: Locator;
  readonly button: (label: string) => Locator;
}

/** The row with this name ("Find"). */
export function panelRow(frame: FrameLocator, name: string): PanelRow {
  const row = frame.getByRole("region", { name, exact: true });
  const button = (label: string) => row.getByRole("button", { name: label, exact: true });
  return { row, field: row.getByRole("textbox"), outcome: row.getByRole("status"), button };
}

/** The marks seen in the region that scrolls, without those that are only near the view. */
export async function seenMarks(region: Locator): Promise<Marks> {
  return region.evaluate((element: Mark) => {
    const view = element.getBoundingClientRect();
    const { highlights } = (globalThis as unknown as { CSS: { highlights: Map<string, Iterable<Mark>> } })
      .CSS;
    const seen = (name: string) =>
      [...(highlights.get(name) ?? [])]
        .filter((mark) => {
          const { left, right, top, bottom } = mark.getBoundingClientRect();
          return left >= view.left && right <= view.right && top >= view.top && bottom <= view.bottom;
        })
        .map(String);
    return { current: seen("current"), found: seen("found") };
  });
}
