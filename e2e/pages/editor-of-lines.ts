import { expect, type Page } from "@playwright/test";
import { DescribedScreen } from "./described-screen.ts";
import { LargeText } from "./large-text.ts";

/**
 * The text of a `.lines` file in its tab: shown by the sample viewer "Lines" or by the editor "Line editor"
 * of the plugin `sample-editor`, which have the file's name and differ in what their text is called.
 */
export class LinesInTab {
  readonly screen: DescribedScreen;
  readonly viewed: LargeText;
  readonly edited: LargeText;

  constructor(page: Page, file: string) {
    this.screen = new DescribedScreen(page, file);
    this.viewed = new LargeText(page, "Lines", this.screen.root);
    this.edited = new LargeText(page, "Draft", this.screen.root);
  }

  async expectViewed(line: number): Promise<void> {
    await this.viewed.expectFirstLine(line);
    await expect(this.edited.text).toBeHidden();
  }

  async expectEdited(line: number): Promise<void> {
    await this.edited.expectFirstLine(line);
    await expect(this.viewed.text).toBeHidden();
  }
}
