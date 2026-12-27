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

export async function frameHeights(page: Page, app: FdashApp): Promise<FrameHeights> {
  const height = async (locator: Locator): Promise<number> => (await locator.boundingBox())?.height ?? 0;
  return {
    viewport: page.viewportSize()?.height ?? 0,
    panel: await height(app.left.region),
    header: await height(page.getByRole("banner")),
    // The band of messages lies over the whole status line.
    statusLine: await height(page.getByRole("status", { name: "Messages", exact: true })),
    functionKeys: await height(page.getByRole("toolbar", { name: "Function keys" })),
  };
}
