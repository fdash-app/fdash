import type { Locator } from "@playwright/test";

/**
 * Where what one sees of a status line's button starts. With a mouse its box reaches over what is above the line by a
 * transparent border, so that it is a target of 24 px (`--fd-line-reach` of ui-kit).
 */
export async function drawnTop(button: Locator): Promise<number> {
  const box = await button.boundingBox();
  if (box === null) throw new Error("The button is not shown");
  return box.y + (await button.evaluate((element: { clientTop: number }) => element.clientTop));
}
