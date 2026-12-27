import type { Page } from "@playwright/test";

/**
 * Ctrl with the key labelled `letter` on a keyboard of another layout, where a US keyboard has the key `code`: a real key
 * event of the browser, which Playwright's own keyboard sends only as a US one.
 */
export async function pressControlOnLayout(page: Page, letter: string, code: string): Promise<void> {
  const session = await page.context().newCDPSession(page);
  const event = {
    key: letter,
    code,
    windowsVirtualKeyCode: letter.toUpperCase().charCodeAt(0),
    // Ctrl, in the numbers of the protocol.
    modifiers: 2,
  };
  await session.send("Input.dispatchKeyEvent", { type: "rawKeyDown", ...event });
  await session.send("Input.dispatchKeyEvent", { type: "keyUp", ...event });
  await session.detach();
}
