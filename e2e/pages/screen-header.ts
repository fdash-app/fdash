import { expect, type Locator, type Page } from "@playwright/test";
import { UNIT_PX } from "../../packages/ui-kit/src/density.ts";

/** What a described screen has at the top of its tab, and the room it leaves to the screen. */
export class ScreenHeader {
  readonly #name: string;
  /** The tab's own part of the page, which has the name of the tab also when nothing shows it. */
  readonly region: Locator;

  constructor(page: Page, name: string) {
    this.#name = name;
    this.region = page.getByRole("region", { name, exact: true });
  }

  title(text = this.#name): Locator {
    return this.region.getByRole("heading", { name: text, exact: true });
  }

  field(name: string): Locator {
    return this.region.getByRole("textbox", { name, exact: true });
  }

  select(name: string): Locator {
    return this.region.getByRole("combobox", { name, exact: true });
  }

  button(name: string): Locator {
    return this.region.getByRole("button", { name, exact: true });
  }

  get #screen(): Locator {
    return this.region.getByRole("group", { name: this.#name, exact: true });
  }

  /** Its height; zero where the screen begins at the top of the tab. */
  async height(): Promise<number> {
    const [region, screen] = await Promise.all([this.region.boundingBox(), this.#screen.boundingBox()]);
    if (region === null || screen === null) throw new Error("The screen is not shown");
    return screen.y - region.y;
  }

  /** It is a line as the path row is, whatever stands in it. */
  async expectOneUnit(): Promise<void> {
    await expect.poll(() => this.height()).toBe(UNIT_PX.compact);
  }

  async expectNone(): Promise<void> {
    await expect(this.title()).toBeHidden();
    await expect.poll(() => this.height()).toBe(0);
  }

  /** It stands in the header with some room above and below it. */
  async expectWithin(control: Locator): Promise<void> {
    await expect(control).toBeVisible();
    const free = async () => {
      const [region, box] = await Promise.all([this.region.boundingBox(), control.boundingBox()]);
      if (region === null || box === null) return -1;
      const above = box.y - region.y;
      return Math.min(above, (await this.height()) - above - box.height);
    };
    await expect.poll(free).toBeGreaterThanOrEqual(1);
  }

  /** Whether a press there moves the window that the header is the strip of, which only the app's own window does. */
  async expectDrags(part: Locator, drags: boolean): Promise<void> {
    const how = await part.evaluate((element: Styled) => {
      const { getComputedStyle } = element.ownerDocument.defaultView;
      let at: Styled | null = element;
      while (at !== null) {
        const region = getComputedStyle(at).getPropertyValue("-webkit-app-region");
        if (region === "drag" || region === "no-drag") return region;
        at = at.parentElement;
      }
      return "no-drag";
    });
    expect(how).toBe(drags ? "drag" : "no-drag");
  }

  /** "Attach back" of a window of its own is the last thing in its strip, at the end of the row. */
  async expectAttachAtEnd(windowWidth: number): Promise<void> {
    const attach = this.button("Attach back");
    // Asked until it answers: the first drawing of the screen puts the button into the strip anew.
    const end = async () => {
      const box = await attach.boundingBox();
      return box === null ? 0 : box.x + box.width;
    };
    await expect.poll(end).toBeGreaterThan(windowWidth - 24);
    await this.expectDrags(attach, false);
  }
}

/** The part of the page that is used here (the e2e code is compiled without the DOM types). */
interface Styled {
  readonly parentElement: Styled | null;
  readonly ownerDocument: {
    readonly defaultView: {
      readonly getComputedStyle: (of: Styled) => { getPropertyValue(name: string): string };
    };
  };
}
