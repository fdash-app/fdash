import { expect, type Locator, type Page } from "@playwright/test";
import type { FdashApp } from "./fdash-app.ts";

const TITLE = "Unsaved changes";

/** fdash's list of the files with unsaved changes (module `unsaved-changes`), a dialog or a sheet. */
export class UnsavedChangesList {
  readonly #page: Page;

  constructor(page: Page) {
    this.#page = page;
  }

  /** Its command in the app menu. */
  command(app: FdashApp): Locator {
    return app.header.menu.getByRole("menuitem", { name: TITLE, exact: true });
  }

  get dialog(): Locator {
    return this.#page.getByRole("dialog", { name: TITLE, exact: true });
  }

  file(name: string): Locator {
    return this.dialog.getByRole("region", { name, exact: true });
  }

  async open(name: string): Promise<void> {
    await this.dialog.getByRole("button", { name: `Open ${name}`, exact: true }).click();
    await expect(this.dialog).toBeHidden();
  }

  /** Asks to discard the changes of a file and answers. */
  async discard(name: string, answer: "Discard changes" | "Cancel"): Promise<void> {
    await this.dialog.getByRole("button", { name: `Discard the changes of ${name}`, exact: true }).click();
    const question = this.#page.getByRole("alertdialog", {
      name: `Discard the changes of ${name}?`,
      exact: true,
    });
    await question.getByRole("button", { name: answer, exact: true }).click();
    await expect(question).toBeHidden();
  }

  async close(): Promise<void> {
    await this.#page.keyboard.press("Escape");
    await expect(this.dialog).toBeHidden();
  }
}
