import { expect, type FrameLocator, type Locator } from "@playwright/test";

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

interface Row extends Mark {
  readonly scrollWidth: number;
  readonly clientWidth: number;
  readonly textContent: string;
  readonly children: Iterable<Row>;
}

interface Ranges {
  createRange(): { selectNodeContents(of: object): void; getClientRects(): Iterable<Box> };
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

/** Everything in the row can be seen: nothing is cut or lies over another part, and what came of it stands in one line. */
export async function expectRowFits({ row, outcome }: PanelRow): Promise<void> {
  const seen = await row.evaluate((element: Row) => {
    const parts = [...element.children].map((part) => ({ part, box: part.getBoundingClientRect() }));
    const view = element.getBoundingClientRect();
    const isOver = (a: Box, b: Box) =>
      a.left < b.right - 0.5 && b.left < a.right - 0.5 && a.top < b.bottom - 0.5 && b.top < a.bottom - 0.5;
    return {
      cut: parts
        .filter(({ box }) => box.left < view.left || box.right > view.right)
        .map(({ part }) => part.textContent),
      over: parts
        .filter(({ box }, index) => parts.slice(index + 1).some((other) => isOver(box, other.box)))
        .map(({ part }) => part.textContent),
      isWider: element.scrollWidth > element.clientWidth,
    };
  });
  expect(seen).toEqual({ cut: [], over: [], isWider: false });
  const said = await outcome.evaluate((element: Mark & { readonly ownerDocument: Ranges }) => {
    const range = element.ownerDocument.createRange();
    range.selectNodeContents(element);
    const lines = [...range.getClientRects()];
    const { right } = element.getBoundingClientRect();
    return {
      lines: new Set(lines.map(({ top }) => top)).size,
      isCut: lines.some((line) => line.right > right + 0.5),
    };
  });
  expect(said).toEqual({ lines: 1, isCut: false });
}
