import type { Page } from "@playwright/test";
import { patchPluginSettings } from "./fixtures/plugin-settings.ts";
import { rememberedOn } from "./fixtures/remembered-screens.ts";
import { expect, test } from "./fixtures/test.ts";
import { HUGE_LINES, hugeLine, writeHugeText, writeText } from "./fixtures/work-root.ts";
import { DescribedScreen } from "./pages/described-screen.ts";
import { FdashApp } from "./pages/fdash-app.ts";
import { holdKey } from "./pages/held-key.ts";
import { LargeText } from "./pages/large-text.ts";
import { ViewerPlace } from "./pages/viewer-place.ts";

/** The text viewer is a screen of a plugin: what follows of that beside what `desktop-large-text.spec.ts` asks of any viewer of texts. */
const HUGE = "huge.txt";
const MESSAGES = "/plugins/text-viewer/screens/text-viewer.view/messages";

test.beforeEach(() => writeHugeText());

async function view(app: FdashApp, page: Page, file = HUGE): Promise<LargeText> {
  await app.open();
  await app.left.goTo("/work/texts");
  await app.left.expectFolder("texts");
  await app.left.cursorTo(file);
  await app.left.list.press("F3");
  const text = new LargeText(page, file);
  await text.expectFirstLine(1);
  return text;
}

test("while the plugin answers nothing the text scrolls and the next match is found", async ({ page }) => {
  const app = new FdashApp(page);
  const text = await view(app, page);
  await text.button("Find").click();
  const find = text.panel("Find");
  await find.field.fill("4999");
  await find.field.press("Enter");
  await expect(find.outcome).toHaveText("1 of 35");
  const held = await app.traffic.holdRequests(MESSAGES);
  await find.button("Next").click();
  await held.expectHeld();
  await text.expectLineSeen(14_999);
  await find.field.press("Shift+Enter");
  await text.expectLineSeen(4999);
  // A key that a button leaves over is the text's.
  await find.button("Next").press("End");
  await text.expectLastRow(hugeLine(HUGE_LINES));
  await text.expectPosition(100);
  await held.release();
  await expect(find.outcome).toHaveText(/ of 35$/);
});

test("while the viewer does not open, the keys that leave it work, also after a shortcut of it", async ({
  page,
}) => {
  const app = new FdashApp(page);
  await app.open();
  await app.left.goTo("/work/texts");
  await app.left.expectFolder("texts");
  const held = await app.traffic.holdRequests("/plugins/text-viewer/screens/text-viewer.view");
  const viewer = new DescribedScreen(page, HUGE).root;
  const openAndPress = async (...keys: readonly string[]) => {
    await app.left.cursorTo(HUGE);
    await app.left.list.press("F3");
    await expect(viewer).toBeFocused();
    for (const key of keys) await viewer.press(key);
  };
  for (const key of ["Escape", "Alt+w"]) {
    await openAndPress("Control+f", key);
    await expect(viewer).toHaveCount(0);
  }
  // Back to the file, as from any viewer.
  await openAndPress("Control+f", "F3");
  await app.left.expectFocused();
  await held.release();
});

test("after a press in the header the arrows and Page Down scroll the text", async ({ page }) => {
  const app = new FdashApp(page);
  const text = await view(app, page);
  await text.switch("Numbers");
  // The focus came back from the menu to what opened it.
  const more = text.button("More");
  await expect(more).toBeFocused();
  await more.press("ArrowDown");
  await text.expectFirstLineIn(2, 5);
  await more.press("PageDown");
  await text.expectFirstLineIn(15, 100);
  await more.press("Home");
  await text.expectFirstLine(1);
});

test("a text that is there after a reload asks for no settings, which its plugin reads itself", async ({
  page,
}) => {
  const app = new FdashApp(page);
  const text = await view(app, page);
  const settings: string[] = [];
  page.on(
    "request",
    (request) => /text-viewer\/settings$/.test(request.url()) && settings.push(request.url()),
  );
  await new ViewerPlace(page).whenKept(/huge/);
  await app.history.reload();
  await text.expectFirstLine(1);
  expect(settings).toEqual([]);
});

test("Escape closes the open row first and then the viewer, wherever the focus is", async ({ page }) => {
  const app = new FdashApp(page);
  const text = await view(app, page);
  const find = text.panel("Find");
  await text.button("Find").click();
  await expect(find.field).toBeFocused();
  await text.text.focus();
  await app.press("Escape");
  await expect(find.row).toBeHidden();
  await text.button("Go to").click();
  const line = text.panel("Go to line");
  await expect(line.field).toBeFocused();
  await text.button("More").focus();
  await app.press("Escape");
  await expect(line.row).toBeHidden();
  await expect(text.text).toBeVisible();
  // Held on, it closes the row only.
  await text.button("Find").click();
  await expect(find.field).toBeFocused();
  await text.text.focus();
  await page.keyboard.down("Escape");
  await expect(find.row).toBeHidden();
  await page.keyboard.down("Escape");
  await page.keyboard.down("Escape");
  await page.keyboard.up("Escape");
  await expect(text.text).toBeVisible();
  await text.text.focus();
  await app.press("Escape");
  await expect(text.text).toBeHidden();
});

test("a text that takes long says that it is loading", async ({ page }) => {
  const app = new FdashApp(page);
  await app.open();
  await app.left.goTo("/work/texts");
  await app.left.cursorTo(HUGE);
  const reads = await app.traffic.holdContentReads();
  await app.left.list.press("F3");
  const text = new LargeText(page, HUGE);
  await expect(text.loading).toHaveText("Loading…");
  await expect(text.text).toHaveAttribute("aria-busy", "true");
  await reads.release();
  await text.expectFirstLine(1);
  await expect(text.loading).toBeHidden();
  await expect(text.text).toHaveAttribute("aria-busy", "false");
});

test("the setting says from which length on a line is broken, also in a text that is open", async ({
  page,
  request,
}) => {
  const long = "long-lines.txt";
  writeText(long, `Line 1 ${"x".repeat(5000)}\nLine 2 end\n`);
  const app = new FdashApp(page);
  const text = await view(app, page, long);
  await text.switch("Wrap");
  await text.expectFirstRowLength(2048);
  await patchPluginSettings(request, "text-viewer", { breakLinesAfter: "16" });
  await text.expectFirstRowLength(5007);
  await patchPluginSettings(request, "text-viewer", { breakLinesAfter: null });
  await text.expectFirstRowLength(2048);
});

test("a held Enter goes from match to match", async ({ page }) => {
  const app = new FdashApp(page);
  const text = await view(app, page);
  await text.button("Find").click();
  const find = text.panel("Find");
  await find.field.fill("4999");
  await find.field.press("Enter");
  await expect(find.outcome).toHaveText("1 of 35");
  await holdKey(page, "Enter", () => expect(find.outcome).toHaveText(/^([4-9]|\d\d) of 35$/));
});

test("the open row and its text are there after a reload, and the look for the next file too", async ({
  page,
  request,
}) => {
  const app = new FdashApp(page);
  const text = await view(app, page);
  await text.switch("Numbers");
  await expect.poll(() => rememberedOn(request, "text-viewer")).toEqual(["computer"]);
  await text.button("Find").click();
  const find = text.panel("Find");
  await find.field.fill("needle");
  await expect(find.outcome).toHaveText("Press Enter to search");
  await new ViewerPlace(page).whenKept(/needle/);
  await app.history.reload();
  await expect(find.field).toHaveValue("needle");
  await expect(find.outcome).toHaveText("Press Enter to search");
  await text.expectSwitched("Numbers", true);
});

test("Find in the header opens its row and closes it, and says which", async ({ page }) => {
  const app = new FdashApp(page);
  const text = await view(app, page);
  const [find, line] = [text.panel("Find"), text.panel("Go to line")];
  const button = text.button("Find");
  await expect(button).toHaveAttribute("aria-expanded", "false");
  await button.click();
  await expect(find.field).toBeFocused();
  await expect(button).toHaveAttribute("aria-expanded", "true");
  // The keys that opened it lead back into it.
  await text.text.focus();
  await app.press("Control+f");
  await expect(find.field).toBeFocused();
  await text.button("Go to").click();
  await expect(line.field).toBeFocused();
  await expect(find.row).toBeHidden();
  await expect(button).toHaveAttribute("aria-expanded", "false");
  await text.button("Go to").click();
  await expect(line.row).toBeHidden();
  await expect(text.text).toBeFocused();
});

test("the name in the header is cut before a tool goes, in a narrow panel", async ({ page }) => {
  const name = `${"a-long-name-".repeat(12)}.txt`;
  writeText(name, `${hugeLine(1)}\n`);
  const app = new FdashApp(page);
  await view(app, page, name);
  await app.resizeTo(800);
  await app.viewers.expectHeaderButtons(name, ["Find", "Go to", "More"]);
  await app.expectNoPageOverflow();
});

test("the encoding is chosen behind the dots, and the line under the text says when it was guessed", async ({
  page,
}) => {
  const name = "czech.txt";
  // "Příliš žluťoučký kůň" in Windows-1250.
  writeText(name, Buffer.from("50f8ed6c699a209e6c759d6f75e86bfd206bf9f20a", "hex"));
  const app = new FdashApp(page);
  await app.open();
  await app.left.goTo("/work/texts");
  await app.left.cursorTo(name);
  await app.left.list.press("F3");
  const text = new LargeText(page, name);
  await expect(text.text).toContainText("Příliš žluťoučký kůň");
  await app.viewers.expectSaid(name, "Windows-1250 (guessed)");
  // The choice is the viewer's, so fdash has none above the text.
  await expect(text.encoding).toHaveCount(0);
  await text.chooseEncoding("Windows-1252");
  await expect(text.text).toContainText("Pøíliš");
  await app.viewers.expectNotSaid(name, "(guessed)");
  await text.chooseEncoding("Automatic");
  await expect(text.text).toContainText("Příliš žluťoučký kůň");
});
