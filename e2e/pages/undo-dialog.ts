import { expect, type Locator, type Page } from "@playwright/test";

/** The verb of Undo (the feature module `undo`) on a job's chip, row and outcome card ("Undo <label>"). */
export const UNDO = "Undo";

/** The preview of an undo: what goes back, each with a checkbox, and what stays as it is and why. */
export class UndoDialog {
  readonly dialog: Locator;

  /** `label`: the long label of the job that goes back. */
  constructor(page: Page, label: string, verb: "Undo" | "Redo" = "Undo") {
    this.dialog = page.getByRole("dialog", { name: `${verb}: ${label}`, exact: true });
  }

  /** What it says of the whole ("1 item goes back. 1 stays as it is."). */
  async expectSummary(text: string): Promise<void> {
    await expect(this.dialog).toContainText(text);
  }

  async expectNotSaid(text: string): Promise<void> {
    await expect(this.dialog).not.toContainText(text);
  }

  step(text: string): Locator {
    return this.dialog.getByRole("checkbox", { name: text, exact: true });
  }

  /** An item that stays, with its reason. */
  async expectStays(path: string, reason: string): Promise<void> {
    const list = this.dialog.getByRole("list", { name: /^Stay as they are/ });
    await expect(list).toContainText(`${path}${reason}`);
  }

  /** Enter would press this button. */
  async expectFocused(name: string): Promise<void> {
    await expect(this.confirmButton(name)).toBeFocused();
  }

  confirmButton(name: string): Locator {
    return this.dialog.getByRole("button", { name, exact: true });
  }

  async cancel(): Promise<void> {
    await this.dialog.getByRole("button", { name: "Cancel", exact: true }).click();
    await expect(this.dialog).toBeHidden();
  }
}
