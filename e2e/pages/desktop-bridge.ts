import { expect, type Page } from "@playwright/test";

/** What a frame of the app window, a plugin's page among them, can reach of the desktop app. */
export class DesktopBridgeReach {
  readonly #page: Page;

  constructor(page: Page) {
    this.#page = page;
  }

  /** No frame has the bridge to the desktop app's main process. */
  async expectNoneFromFrames(): Promise<void> {
    const page = this.#page;
    const frames = page.frames().filter((frame) => frame !== page.mainFrame());
    expect(frames.length).toBeGreaterThan(0);
    for (const frame of frames) expect(await frame.evaluate(() => "fdashDesktop" in globalThis)).toBe(false);
  }
}
