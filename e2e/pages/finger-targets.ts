import { expect, type Locator } from "@playwright/test";
import { UNIT_PX } from "../../packages/ui-kit/src/density.ts";

/** An element as far as what is hit at a point is asked for (the e2e code has no DOM types). */
interface Hit {
  getBoundingClientRect(): Readonly<Record<"left" | "top" | "right" | "bottom", number>>;
  contains(other: object | null): boolean;
  readonly ownerDocument: { elementFromPoint(x: number, y: number): object | null };
}

/** A finger hits it 44 px high and wide, and it is all in a window of this width. */
export async function expectForFinger(target: Locator, width: number): Promise<void> {
  const box = await target.boundingBox();
  if (box === null) throw new Error("It is not shown");
  expect(box.x).toBeGreaterThanOrEqual(0);
  expect(box.x + box.width).toBeLessThanOrEqual(width);
  const missed = await target.evaluate((element: Hit) => {
    const { left, right, top, bottom } = element.getBoundingClientRect();
    const [x, y] = [(left + right) / 2, (top + bottom) / 2];
    const corners = [-21, 21].flatMap((across) => [-21, 21].map((down) => [x + across, y + down] as const));
    return corners.filter(
      ([at, down]) => !element.contains(element.ownerDocument.elementFromPoint(at, down)),
    );
  });
  expect(missed).toEqual([]);
}

/**
 * The header is as high as the path row, and its buttons are hit as those of it: 44 px wide, over the height of the line. So none takes a press
 * from the one beside it, from the tab above or from what stands below.
 */
export async function expectHeaderForFinger(
  viewer: Locator,
  names: readonly string[],
  width: number,
): Promise<void> {
  const frame = await viewer.boundingBox();
  if (frame === null) throw new Error("The viewer is not shown");
  for (const name of names) {
    const target = viewer.getByRole("button", { name, exact: true });
    const box = await target.boundingBox();
    if (box === null) throw new Error(`${name} is not shown`);
    expect(box.x).toBeGreaterThanOrEqual(0);
    expect(box.x + box.width).toBeLessThanOrEqual(width);
    const hits = (downs: readonly number[]) =>
      target.evaluate((element: Hit, ys) => {
        const { left, right } = element.getBoundingClientRect();
        return ys.flatMap((y) =>
          [-21, 0, 21].map((across) =>
            element.contains(element.ownerDocument.elementFromPoint((left + right) / 2 + across, y)),
          ),
        );
      }, downs);
    const [top, end] = [frame.y, frame.y + UNIT_PX.compact];
    expect(await hits([top + 1, end - 2]), `${name} over its line`).toEqual(Array(6).fill(true));
    expect(await hits([top - 1, end + 1]), `${name} beyond its line`).toEqual(Array(6).fill(false));
  }
}
