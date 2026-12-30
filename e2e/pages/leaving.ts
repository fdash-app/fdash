import { expect, type Page } from "@playwright/test";

/**
 * From now on the page asks to stay, as it does while a text is on its way to a plugin. Whether one is at the moment a test
 * leaves the page is a race, so the page is made to ask; what fdash then does is its own.
 */
export async function holdAsWithUnsentText(page: Page): Promise<void> {
  await page.evaluate("addEventListener('beforeunload', (event) => event.preventDefault())");
}

/** The browser asks once before it leaves the page, and the user stays. */
export async function stayWhenAsked(page: Page, leaving: () => Promise<void>): Promise<void> {
  // Answered at once: until then whatever leaves the page waits too.
  const asked = page.waitForEvent("dialog").then(async (dialog) => {
    await dialog.dismiss();
    return dialog.type();
  });
  await leaving();
  expect(await asked).toBe("beforeunload");
}

/** The user wants to load the page again, and stays when the browser asks. */
export const stayInsteadOfReload = (page: Page): Promise<void> =>
  // Playwright's own reload waits for a page that never comes.
  stayWhenAsked(page, () => page.evaluate("location.reload()"));

/** Waits until the page would not ask before it goes: until then something typed is only in it. */
export async function expectFreeToGo(page: Page): Promise<void> {
  // Asked as the browser asks: `false` while a listener wants the page to stay.
  const goes = "dispatchEvent(new Event('beforeunload', { cancelable: true }))";
  await expect.poll(() => page.evaluate(goes)).toBe(true);
}

/** The page goes without a question. */
export async function goWithoutQuestion(page: Page, leaving: () => Promise<void>): Promise<void> {
  const asked: string[] = [];
  page.on("dialog", (dialog) => {
    asked.push(dialog.type());
    void dialog.accept();
  });
  await leaving();
  expect(asked).toEqual([]);
}

/**
 * In the desktop app nobody is asked: the page stays at once. Playwright is told of a question all the same, and holds up a page
 * whose question nobody takes.
 */
export function electronAnswersItself(page: Page): void {
  page.on("dialog", (dialog) => void dialog.dismiss().catch(() => undefined));
}
