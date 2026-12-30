import type { Page } from "@playwright/test";
import {
  deleteEdited,
  expectKept,
  expectNothingKept,
  readEdited,
  readEditedBytes,
  writeEdited,
} from "./fixtures/edited-files.ts";
import { expect, test } from "./fixtures/test.ts";
import { enableEditor } from "./fixtures/work-root.ts";
import { DetachedWindow } from "./pages/detached-window.ts";
import { EditedText } from "./pages/edited-text.ts";
import { FdashApp } from "./pages/fdash-app.ts";

/** A text that is edited in the screen of a plugin (ADR-0061): typing, undo, saving and what the text can be. */
const FILE = "a.lines";

test.beforeEach(({ request }) => enableEditor(request));

async function edit(page: Page, content: string | Uint8Array = "one\ntwo\n") {
  writeEdited(FILE, content);
  const app = new FdashApp(page);
  await app.open();
  await app.left.goTo("/work/lines");
  await app.left.expectFocused();
  await app.left.cursorTo(FILE);
  await app.left.list.press("F4");
  return { app, text: new EditedText(page, FILE) };
}

const expectFile = (text: string) => expect.poll(() => readEdited(FILE)).toBe(text);

test("what is typed is kept at once, and is in the file after a save without the preview", async ({
  page,
  request,
}) => {
  const { text } = await edit(page);
  await text.expectEditable("one\ntwo\n");
  await expect(text.button("Save now")).toBeDisabled();
  await text.type("X", 3);
  await expectKept(request, "oneX\ntwo\n");
  expect(readEdited(FILE)).toBe("one\ntwo\n");
  await text.expectState("Changed");
  await text.expectPlace("1", 5);
  await text.saveNow();
  await expectFile("oneX\ntwo\n");
  await text.expectState("editing");
  await expectNothingKept(request);
  await expect(text.button("Save now")).toBeDisabled();
});

test("a save shows its plan first, and nothing is written when that is closed", async ({ page, request }) => {
  const { app, text } = await edit(page);
  await text.expectEditable();
  await text.type("X", 0);
  const plan = `Save "${FILE}"`;
  await text.press("Control+S");
  await app.plugins.expectOperationCount(plan, 1);
  await app.plugins.cancelPlan(plan);
  await text.expectNote("it was cancelled.");
  expect(readEdited(FILE)).toBe("one\ntwo\n");
  // Before anything else asks the core for the changes, which would tell the page that the save is over.
  await text.press("Control+S");
  await app.plugins.expectOperationCount(plan, 1);
  await expectKept(request, "Xone\ntwo\n");
  await app.plugins.runPlan(plan);
  await expectFile("Xone\ntwo\n");
  await text.expectState("editing");
});

test("undo and redo go back over a save, by the keys and the buttons", async ({ page }) => {
  const { text } = await edit(page);
  await text.expectEditable();
  await text.type("AB", 0);
  await text.saveNow();
  await expectFile("ABone\ntwo\n");
  await text.expectState("editing");
  await text.press("Control+Z");
  await text.expectText("one\ntwo\n");
  await text.expectState("Changed");
  await text.saveNow();
  await expectFile("one\ntwo\n");
  await text.button("Redo").click();
  await text.expectText("ABone\ntwo\n");
  await text.button("Undo").click();
  await text.expectText("one\ntwo\n");
  await text.expectState("editing");
});

test("what is typed while a save runs stays unsaved, and the next save writes it", async ({ page }) => {
  const { text } = await edit(page);
  await text.expectEditable();
  await text.type("A", 0);
  await text.saveNow();
  await text.type("B");
  await expectFile("Aone\ntwo\n");
  await text.expectText("ABone\ntwo\n");
  await text.expectState("Changed");
  await text.saveNow();
  await expectFile("ABone\ntwo\n");
  await text.expectState("editing");
});

test("a letter that the encoding lacks is named, and saved as UTF-8 when the user says so", async ({
  page,
}) => {
  // "Žluť" in Windows-1250.
  const { text } = await edit(page, Buffer.from([0x8e, 0x6c, 0x75, 0x9d, 0x0a]));
  await text.expectEditable("Žluť\n");
  await text.type("č", 4);
  await text.saveNow();
  await expect.poll(() => readEditedBytes(FILE).toString("hex")).toBe("8e6c759de80a");
  await text.paste("日");
  await text.expectNote("Windows-1250 lacks these letters, so they cannot be saved: 日", "Change to UTF-8");
  await text.answer("Change to UTF-8");
  await text.expectNoNote();
  await text.expectText("Žluťč日\n");
  await text.saveNow();
  await expectFile("Žluťč日\n");
});

test("a tab with a letter that fdash cannot keep does not go to a window, and does once it can", async ({
  page,
}) => {
  const { app, text } = await edit(page, Buffer.from([0x8e, 0x6c, 0x75, 0x9d, 0x0a]));
  await text.expectEditable("Žluť\n");
  await text.type("日", 4);
  await DetachedWindow.ask(app, FILE, `${FILE}, not saved`);
  await expect(app.messages.region).toContainText("fdash has not got everything that was typed in this tab");
  await text.expectText("Žluť日\n");
  await text.answer("Change to UTF-8");
  await text.expectNoNote();
  const window = await DetachedWindow.open(app, page, FILE, `${FILE}, not saved`);
  await new EditedText(window.page, FILE).expectText("Žluť日\n");
});

test("line ends stay as they are, and a new line has that of most", async ({ page }) => {
  const { text } = await edit(page, "one\r\ntwo\nthree\r\n");
  await text.expectEditable("one\ntwo\nthree\n");
  await text.screen.expectText("utf-8 crlf mixed");
  await text.goTo(7);
  await text.press("Enter");
  await text.type("new");
  await text.saveNow();
  await expectFile("one\r\ntwo\r\nnew\nthree\r\n");
});

test("letters that are composed come once, whole, and nothing disturbs them", async ({ page, request }) => {
  const { text } = await edit(page, "");
  await text.expectEditable("");
  await text.compose("に", "にほ", "日本");
  await text.rest();
  await text.expectText("日本");
  await text.commit("日本語");
  await text.expectText("日本語");
  await expectKept(request, "日本語");
  await text.saveNow();
  await expectFile("日本語");
  await text.press("Control+Z");
  await text.expectText("");
});

test("200 KB that are pasted are kept and saved", async ({ page, request }) => {
  const { text } = await edit(page);
  await text.expectEditable();
  const many = "A line that was copied from somewhere else.\n".repeat(4700);
  await text.goTo(4);
  await text.paste(many);
  await expectKept(request, `one\n${many}two\n`);
  await text.saveNow();
  await expectFile(`one\n${many}two\n`);
  await text.press("Control+Z");
  await text.expectText("one\ntwo\n");
});

test("a file of 256 KiB is edited, and one byte more is only read", async ({ page }) => {
  const whole = `${"a".repeat(63)}\n`.repeat(4096);
  const { app, text } = await edit(page, whole);
  await text.expectEditable();
  await text.type("X", 0);
  await text.saveNow();
  await expectFile(`X${whole}`);
  await text.expectState("editing");
  await text.expectNoNote();
  // As long as it is open it goes on, although it is larger now; opened anew it is only read.
  await text.type("Y");
  await text.press("Control+Z");
  await text.expectState("editing");
  await text.screen.closeTab();
  await app.left.expectFocused();
  await app.left.list.press("F4");
  await text.expectNote("The file is larger than 256 KiB. It can only be read.");
  await expect(text.read).toBeVisible();
  await text.expectState("tooLarge");
  await expect(text.button("Save now")).toBeDisabled();
});

test("the screen may want the text only read, which waits for what is not saved", async ({ page }) => {
  const { text } = await edit(page);
  await text.expectEditable();
  await text.type("X", 0);
  await text.button("Only read").click();
  await text.expectEditable("Xone\ntwo\n");
  await text.type("Y");
  await text.saveNow();
  await expect(text.read).toBeVisible();
  expect(readEdited(FILE)).toBe("XYone\ntwo\n");
  await text.button("Only read").click();
  await text.expectEditable("XYone\ntwo\n");
});

test("a match is selected while the user types what to look for, and Enter goes to the next", async ({
  page,
}) => {
  const { text } = await edit(page, "tea\ncoffee\ntea\n");
  await text.expectEditable();
  await text.button("Find").click();
  await text.screen.field("Find").pressSequentially("tea");
  await text.expectPlace("1", 4);
  await text.screen.field("Find").press("Enter");
  await text.expectPlace("3", 4);
  await text.button("Find").click();
  await text.area.pressSequentially("X");
  await text.expectText("tea\ncoffee\nX\n");
});

test("a file that vanishes is written again by the save", async ({ page, request }) => {
  const { text } = await edit(page);
  await text.expectEditable();
  await text.type("X", 0);
  await expectKept(request, "Xone\ntwo\n");
  deleteEdited(FILE);
  await text.saveNow();
  await expectFile("Xone\ntwo\n");
  await text.expectNoNote();
});

test("Tab writes a tab and Shift+Tab leaves the text", async ({ page }) => {
  const { text } = await edit(page);
  await text.expectEditable();
  await text.goTo(0);
  await text.press("Tab");
  await text.expectText("\tone\ntwo\n");
  await text.press("Shift+Tab");
  await expect(text.area).not.toBeFocused();
});
