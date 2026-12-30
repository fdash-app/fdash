import { expect, type Page } from "@playwright/test";
import { DescribedScreen } from "./described-screen.ts";
import { EditedText } from "./edited-text.ts";
import { LargeText } from "./large-text.ts";

/**
 * The text of a `.lines` file in its tab: shown by the sample viewer "Lines" or by the editor "Line editor"
 * of the plugin `sample-editor`, which have the file's name and differ in what their text is called.
 */
export class LinesInTab {
  readonly screen: DescribedScreen;
  readonly viewed: LargeText;
  readonly edited: EditedText;

  constructor(page: Page, file: string) {
    this.screen = new DescribedScreen(page, file);
    this.viewed = new LargeText(page, "Lines", this.screen.root);
    this.edited = new EditedText(page, file);
  }

  async expectViewed(line: number): Promise<void> {
    await this.viewed.expectFirstLine(line);
    await expect(this.edited.area).toBeHidden();
  }

  /** The cursor stands in that line. */
  async expectEdited(line: number): Promise<void> {
    await expect.poll(() => this.edited.line()).toBe(line);
    await expect(this.viewed.text).toBeHidden();
  }
}
