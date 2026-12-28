import type { Page } from "@playwright/test";
import { waitFrames } from "./frames.ts";

/** Holds a key down, also one with modifiers (`Shift+Enter`), which the keyboard says again and again, until something shows. */
export async function holdKey(page: Page, key: string, until: () => Promise<void>): Promise<void> {
  const [main = key, ...modifiers] = key.split("+").reverse();
  let isHeld = true;
  const shown = until().finally(() => {
    isHeld = false;
  });
  // It is told below; until then nobody waits for it.
  shown.catch(() => undefined);
  try {
    for (const modifier of modifiers) await page.keyboard.down(modifier);
    while (isHeld) {
      await page.keyboard.down(main);
      await waitFrames(page, 1);
    }
  } finally {
    for (const each of [main, ...modifiers]) await page.keyboard.up(each);
  }
  await shown;
}
