import type { Page } from "@playwright/test";

/** The frame count `waitFrames` keeps in the page (the e2e code has no DOM types). */
interface FrameCount {
  __e2eFrames?: number;
}

/** What `waitScrollEnd` keeps in the page between its checks (the e2e code has no DOM types). */
interface QuietWindow {
  __e2eQuiet?: { scrolls: number; seen: number; still: number };
  readonly document: {
    addEventListener(
      type: "scroll",
      listener: () => void,
      options: { capture: boolean; passive: boolean },
    ): void;
  };
}

/** Consecutive frames without a scroll event after which the page's own scrolling is at rest. */
const QUIET_FRAMES = 6;

/**
 * Waits for `count` rendered frames of the page: what the browser does on its own between frames
 * (resize observers, its scrolling, a render the app scheduled) has run. The frames are real ones
 * (Playwright polls on its own `requestAnimationFrame`), not the page clock's, which the test
 * controls (docs/testing.md "Time and motion").
 */
export async function waitFrames(page: Page, count: number): Promise<void> {
  const start = Number(await page.evaluate(() => (globalThis as unknown as FrameCount).__e2eFrames ?? 0));
  await page.waitForFunction(
    (target: number) => {
      const view = globalThis as unknown as FrameCount;
      view.__e2eFrames = (view.__e2eFrames ?? 0) + 1;
      return view.__e2eFrames >= target;
    },
    start + count,
    { polling: "raf" },
  );
}

/**
 * Waits until the browser's own scrolling (a fling after a finger, which runs on real frames) is at rest: no scroll event for
 * {@link QUIET_FRAMES} frames. A place on the screen that is read before is another one a frame later.
 */
export async function waitScrollEnd(page: Page): Promise<void> {
  await page.waitForFunction(
    (frames: number) => {
      const view = globalThis as unknown as QuietWindow;
      if (view.__e2eQuiet === undefined) {
        const quiet = { scrolls: 0, seen: 0, still: 0 };
        view.__e2eQuiet = quiet;
        view.document.addEventListener(
          "scroll",
          () => {
            quiet.scrolls += 1;
          },
          { capture: true, passive: true },
        );
      }
      const quiet = view.__e2eQuiet;
      if (quiet.scrolls !== quiet.seen) {
        quiet.seen = quiet.scrolls;
        quiet.still = 0;
        return false;
      }
      quiet.still += 1;
      if (quiet.still < frames) return false;
      quiet.still = 0;
      return true;
    },
    QUIET_FRAMES,
    { polling: "raf" },
  );
}
