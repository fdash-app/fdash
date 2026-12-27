import { type ElectronApplication, expect, test } from "@playwright/test";
import { launchOnWork } from "../fixtures/desktop-work.ts";
import { electronAnswersItself, holdAsWithUnsentText } from "../pages/leaving.ts";

/** What the app asks with a box of the system, which the test answers in its place. */
async function takeQuestions(electron: ElectronApplication) {
  const questions = await electron.evaluateHandle(({ dialog }) => {
    const asked: { readonly text: string; readonly answer: (button: string) => void }[] = [];
    const show = (_window: unknown, box: Electron.MessageBoxOptions) =>
      new Promise<Electron.MessageBoxReturnValue>((resolve) => {
        const { message, detail, buttons = [], defaultId = 0, cancelId = 0 } = box;
        asked.push({
          text: `${message} ${detail} [${buttons.join(", ")}] Enter: ${buttons[defaultId]}, Escape: ${buttons[cancelId]}`,
          answer: (button) => resolve({ response: buttons.indexOf(button), checkboxChecked: false }),
        });
      });
    Object.assign(dialog, { showMessageBox: show });
    return asked;
  });
  return {
    texts: () => questions.evaluate((asked) => asked.map(({ text }) => text)),
    answerLast: (button: string) => questions.evaluate((asked, text) => asked.at(-1)?.answer(text), button),
  };
}

/** Electron itself says nothing when a page wants to stay: the window did not close, and nobody knew why. */
test("asks before an unsent text goes with the main window", async () => {
  const { electron, page, app } = await launchOnWork();
  const questions = await takeQuestions(electron);
  // As the X of the window and Alt+F4 do.
  const close = () => electron.evaluate(({ BrowserWindow }) => BrowserWindow.getAllWindows()[0]?.close());
  const question =
    "Close fdash? What you have typed and not sent is lost. [Close, Stay] Enter: Stay, Escape: Stay";
  try {
    // A page that nobody has touched may not ask to stay.
    await app.left.goTo("/work/docs");
    await app.left.click("readme.txt");
    await holdAsWithUnsentText(page);
    electronAnswersItself(page);
    await close();
    await expect.poll(questions.texts).toEqual([question]);
    await questions.answerLast("Stay");
    await app.left.goTo("/work");
    await app.left.expectFolder("work");

    await close();
    await expect.poll(questions.texts).toEqual([question, question]);
    const ended = electron.waitForEvent("close");
    await questions.answerLast("Close").catch(() => undefined);
    await ended;
  } finally {
    await electron.close().catch(() => undefined);
  }
});
