import type { Locator, Page } from "@playwright/test";
import type { FdashApp } from "./fdash-app.ts";

/** Rendered heights of the dual layout in CSS pixels: the viewport, the left panel and the parts of the frame around it. */
export interface FrameHeights {
  readonly viewport: number;
  readonly panel: number;
  readonly header: number;
  readonly statusLine: number;
  readonly functionKeys: number;
}

const height = async (locator: Locator): Promise<number> => (await locator.boundingBox())?.height ?? 0;

/** The height of the header, which starts at the window's top, in any layout. */
export const headerHeight = (page: Page): Promise<number> => height(page.getByRole("banner"));

/** The lower edge of `part` in the window. */
export async function bottomOf(part: Locator): Promise<number> {
  const box = await part.boundingBox();
  if (box === null) throw new Error("The part is not shown");
  return box.y + box.height;
}

export async function frameHeights(page: Page, app: FdashApp): Promise<FrameHeights> {
  return {
    viewport: page.viewportSize()?.height ?? 0,
    panel: await height(app.left.region),
    header: await headerHeight(page),
    // The band of messages lies over the whole status line.
    statusLine: await height(page.getByRole("status", { name: "Messages", exact: true })),
    functionKeys: await height(page.getByRole("toolbar", { name: "Function keys" })),
  };
}
