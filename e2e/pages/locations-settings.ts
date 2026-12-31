import { type APIRequestContext, expect, type Locator, type Page } from "@playwright/test";
import type { FdashApp } from "./fdash-app.ts";

/** Shows every root under its own name again: the records are stored apart from the settings. */
export async function clearLocations(request: APIRequestContext): Promise<void> {
  const current = await request.get("/api/v1/me/data/locations");
  const saved = await request.put("/api/v1/me/data/locations", {
    headers: { "x-fdash": "1", "if-match": current.headers().etag ?? "" },
    data: { value: [] },
  });
  if (saved.status() !== 200) throw new Error(`Locations not cleared: ${saved.status()}`);
}

/** The settings page "Locations". */
export class LocationsSettings {
  readonly #page: Page;
  readonly #app: FdashApp;

  constructor(page: Page, app: FdashApp) {
    this.#page = page;
    this.#app = app;
  }

  get #dialog(): Locator {
    return this.#app.settings.dialog;
  }

  /** Hides a root by "Hide" in the menu of its item in the roots overview. */
  async hideFromMenu(name: string): Promise<void> {
    // Ctrl makes the right press open the menu at once, whatever the mouse setting.
    await this.#app.left.row(name).click({ button: "right", modifiers: ["Control"] });
    await this.#page.getByRole("menuitem", { name: "Hide", exact: true }).click();
  }

  /** The status line of the overview when every root is hidden. */
  async expectAllHidden(hidden: boolean): Promise<void> {
    const text = "Every location is hidden. The settings show them again.";
    if (hidden) await expect(this.#app.left.status).toHaveText(text);
    else await expect(this.#app.left.status).not.toHaveText(text);
  }

  /** A folder of the left panel’s path, by the name shown. */
  crumb(name: string): Locator {
    return this.#app.left.region.getByRole("button", { name, exact: true });
  }

  async goHome(): Promise<void> {
    await this.#app.left.region.getByRole("button", { name: "Go home" }).click();
  }

  /** Makes the folder of a tab of the left panel the home folder. */
  async setHome(tab: string): Promise<void> {
    await this.#app.left.openTabMenu(tab);
    await this.#page.getByRole("menuitem", { name: "Set as home" }).click();
  }

  /** Whether the places view (Alt+B) offers the root, then closes it. */
  async expectPlace(name: string): Promise<void> {
    await this.#page.keyboard.press("Alt+b");
    const place = this.#page.getByRole("dialog").getByRole("button", { name, exact: true });
    await expect(place).toBeVisible();
    await this.#page.keyboard.press("Escape");
  }

  /** Opens the settings from the app menu and shows the page. */
  async open(): Promise<void> {
    await this.#app.header.choose("Settings");
    await this.#dialog
      .getByRole("navigation", { name: "Categories" })
      .getByRole("button", { name: /^Locations/ })
      .click();
    await expect(this.#dialog.getByRole("heading", { level: 2, name: "Locations" })).toBeVisible();
  }

  /** Searches the settings from their first page and opens the page from the result of that name. */
  async openFromSearch(text: string, result: string): Promise<void> {
    await this.#app.header.choose("Settings");
    await this.#app.settings.find(text);
    await this.row(result).getByRole("button", { name: "Open Locations" }).click();
    await expect(this.#dialog.getByRole("heading", { level: 2, name: "Locations" })).toBeVisible();
  }

  /** Starts "Add location" and picks the folder below a root of the picker's start, one name at a time. */
  async add(root: string, folders: readonly string[]): Promise<void> {
    await this.#dialog.getByRole("button", { name: "Add location" }).click();
    await this.#app.picker.open("Add location", "Locations", root);
    for (const folder of folders) await this.#app.picker.openFolder("Add location", folder);
    await this.#app.picker.choose("Add location");
    await this.#app.picker.expectClosed("Add location");
  }

  /** Removes an added location through the menu of its row. */
  async remove(name: string): Promise<void> {
    await this.#dialog.getByRole("button", { name: `Actions of ${name}`, exact: true }).click();
    await this.#page.getByRole("menuitem", { name: "Remove" }).click();
  }

  /** Renames an added location through the menu of its row. */
  async renameAdded(name: string, to: string): Promise<void> {
    await this.#dialog.getByRole("button", { name: `Actions of ${name}`, exact: true }).click();
    await this.#page.getByRole("menuitem", { name: "Rename" }).click();
    const dialog = this.#page.getByRole("dialog", { name: `Rename “${name}”` });
    await dialog.getByRole("textbox", { name: "Name" }).fill(to);
    await dialog.getByRole("button", { name: "Save" }).click();
    await expect(dialog).toBeHidden();
  }

  /**
   * On the overview, with the cursor on a location: neither keys nor its menu offer anything that would act on the
   * folder behind it.
   */
  async expectNoFileActions(name: string): Promise<void> {
    await this.#app.left.click(name);
    for (const key of ["F2", "F6", "F7", "F8", "Delete", "Shift+F6", "Control+x"])
      await this.#page.keyboard.press(key);
    await expect(this.#page.getByRole("dialog")).toBeHidden();
    await expect(this.#app.left.region.getByRole("textbox")).toBeHidden();
    await this.#app.left.row(name).click({ button: "right", modifiers: ["Control"] });
    await expect(this.#page.getByRole("menuitem", { name: "Hide", exact: true })).toBeVisible();
    for (const item of [/^Delete/, /^Rename/, /^Cut/, /^New folder/]) {
      await expect(this.#page.getByRole("menuitem", { name: item })).toBeDisabled();
    }
    await this.#page.keyboard.press("Escape");
  }

  /** The row of a location, named as it is shown. */
  row(name: string): Locator {
    return this.#dialog.getByRole("region", { name, exact: true });
  }

  shown(name: string): Locator {
    return this.#dialog.getByRole("switch", { name: `Show ${name}`, exact: true });
  }

  async rename(name: string, to: string): Promise<void> {
    const dialog = await this.#startRename(name);
    await dialog.getByRole("textbox", { name: "Name" }).fill(to);
    await dialog.getByRole("button", { name: "Save" }).click();
    await expect(dialog).toBeHidden();
  }

  async useOriginalName(name: string): Promise<void> {
    const dialog = await this.#startRename(name);
    await dialog.getByRole("button", { name: "Use the original name" }).click();
    await expect(dialog).toBeHidden();
  }

  async #startRename(name: string): Promise<Locator> {
    await this.#dialog.getByRole("button", { name: `Rename ${name}`, exact: true }).click();
    const dialog = this.#page.getByRole("dialog", { name: `Rename “${name}”` });
    await expect(dialog).toBeVisible();
    return dialog;
  }
}
