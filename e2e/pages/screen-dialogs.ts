import { expect, type Locator, type Page } from "@playwright/test";

/** What a described screen puts in front of itself: its dialogs, the menu of a row, and the question before a button. */
export class ScreenDialogs {
  readonly #page: Page;

  constructor(page: Page) {
    this.#page = page;
  }

  /** A dialog of the screen, or the question before a button, which has the name of the button. */
  dialog(title: string): Locator {
    const named = { name: title, exact: true };
    return this.#page.getByRole("dialog", named).or(this.#page.getByRole("alertdialog", named));
  }

  field(title: string, name: string): Locator {
    return this.dialog(title).getByLabel(name, { exact: true });
  }

  /** Presses `button` in the question that asks `question`. */
  async answer(question: string, button: string): Promise<void> {
    const asked = this.dialog(button);
    await expect(asked).toContainText(question);
    await asked.getByRole("button", { name: button, exact: true }).click();
    await expect(asked).toBeHidden();
  }

  /** Chooses a button of a row of a table from its menu. */
  async chooseInRow(row: Locator, button: string): Promise<void> {
    await row.getByRole("button", { name: "Actions" }).click();
    await this.#page.getByRole("menuitem", { name: button, exact: true }).click();
  }
}
