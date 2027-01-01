import { readFileSync, rmSync, writeFileSync } from "node:fs";
import { join } from "node:path";
import type { Page } from "@playwright/test";
import {
  deleteEdited,
  expectKept,
  expectNothingKept,
  expectWhole,
  keepTyped,
  readEdited,
  writeEdited,
} from "./fixtures/edited-files.ts";
import { OwnCore } from "./fixtures/own-core.ts";
import { SMOKE_ROOT } from "./fixtures/run-folders.ts";
import { expect, test } from "./fixtures/test.ts";
import { FdashApp } from "./pages/fdash-app.ts";
import { expectFreeToGo, goWithoutQuestion } from "./pages/leaving.ts";
import { TextEditorPage } from "./pages/text-editor.ts";

/**
 * The built-in text editor (ADR-0061), in both layouts: what a user types is saved, asked about, kept or said to be lost,
 * whatever happens to the page, the file or the processes.
 */
const FILE = "notes.txt";
const CHANGED = "Another program changed the file.";
const ANDROID = "android-chromium";

const isPhone = () => test.info().project.name === ANDROID;

/** Opens a file in the editor: F4 with keys, "Open with…" of the viewer's tab with a finger. */
async function openEditor(page: Page, folder: string, file: string, at = "/"): Promise<FdashApp> {
  const app = new FdashApp(page);
  if (isPhone()) {
    await app.openSingle(at);
    await app.single.goTo(folder);
    await app.single.tapRow(file);
    await app.single.longPressTab(file);
    await app.menus.choose(`Tab ${file}`, "Open with…");
    await app.viewers.choose(file, "Text editor");
  } else {
    await app.open(at);
    await app.left.goTo(folder);
    await app.left.expectFocused();
    await app.left.cursorTo(file);
    await app.left.list.press("F4");
  }
  return app;
}

async function edit(page: Page, content = "one\ntwo\n") {
  writeEdited(FILE, content);
  const app = await openEditor(page, "/work/lines", FILE);
  const text = new TextEditorPage(page, FILE);
  await text.expectEditable(content);
  return { app, text };
}

async function closeTab(app: FdashApp, text: TextEditorPage, saved = false): Promise<void> {
  if (isPhone()) await app.single.closeTabButton(FILE).tap();
  else if (saved) await text.screen.closeTab();
  else await text.closeTab();
}

const button = (text: TextEditorPage, name: string) => text.button(name);
const expectFile = (content: string) => expectWhole(() => readEdited(FILE), content);

test("what is typed is said to be changed, and Save writes it without the menu", async ({
  page,
  request,
}) => {
  const { text } = await edit(page);
  await text.expectSaid("Saved");
  await text.expectAbout("UTF-8 · LF");
  await expect(text.save).toBeDisabled();
  await text.type("X", 0);
  await text.expectSaid("Changed");
  await expectKept(request, "Xone\ntwo\n");
  await text.save.click();
  await expectFile("Xone\ntwo\n");
  await text.expectSaid("Saved");
  await expectNothingKept(request);
  await text.type("Y");
  await text.saveNow();
  await expectFile("XYone\ntwo\n");
  await text.goToLine(2);
  await text.expectPlace("2", 1);
});

test("a tab with unsaved changes asks as it closes, and each answer does what it says", async ({
  page,
  request,
}) => {
  const { app, text } = await edit(page);
  await text.type("A", 0);
  await expectKept(request, "Aone\ntwo\n");
  await closeTab(app, text);
  await text.answerClosing("Keep for later");
  await expect(text.screen.root).toBeHidden();

  await openEditor(page, "/work/lines", FILE);
  await text.expectNote(/^Here are unsaved changes from .+\./, "Continue", "Discard");
  await text.answer("Continue");
  await text.expectEditable("Aone\ntwo\n");
  await closeTab(app, text);
  await text.answerClosing("Save");
  await expectFile("Aone\ntwo\n");
  await expectNothingKept(request);

  await openEditor(page, "/work/lines", FILE);
  await text.expectEditable("Aone\ntwo\n");
  await text.type("B", 0);
  await closeTab(app, text);
  await text.answerClosing("Discard");
  await expect(text.screen.root).toBeHidden();
  await expectNothingKept(request);
  expect(readEdited(FILE)).toBe("Aone\ntwo\n");
});

test("a page that is loaded again goes on with what was typed", async ({ page, request }) => {
  const { text } = await edit(page);
  await text.type("w", 0);
  await expectKept(request, "wone\ntwo\n");
  await text.type("or");
  // Until it has arrived at the plugin the page rightly asks before it goes.
  await expectFreeToGo(page);
  await goWithoutQuestion(page, async () => {
    await page.reload();
  });
  await text.expectEditable("worone\ntwo\n");
  await text.expectSaid("Changed");
  await text.saveNow();
  await expectFile("worone\ntwo\n");
});

test("a server that is started again has the unsaved text, and saves it", async ({ page }) => {
  writeEdited(FILE, "one\n");
  const core = await OwnCore.start();
  try {
    await openEditor(page, "/work/lines", FILE, core.origin);
    const text = new TextEditorPage(page, FILE);
    await text.expectEditable("one\n");
    await text.type("a", 0);
    // Killed earlier, the core may have the letter and the page not know it, and then the page rightly asks before it goes.
    await expectFreeToGo(page);
    await core.kill();
    await core.startAgain();
    await goWithoutQuestion(page, async () => {
      await page.reload();
    });
    await text.expectEditable("aone\n");
    await text.saveNow();
    await expectFile("aone\n");
  } finally {
    await core.kill();
  }
});

test("the plugin's process is killed while the user types and while a save runs", async ({ page }) => {
  writeEdited(FILE, "one\n");
  const core = await OwnCore.start();
  try {
    const app = await openEditor(page, "/work/lines", FILE, core.origin);
    const text = new TextEditorPage(page, FILE);
    await text.expectEditable("one\n");
    await text.type("a", 0);
    // fdash starts it again after a moment of the page's clock, which stands until it was seen to be gone.
    await app.stopTime();
    await core.killPlugin("text-editor");
    await text.expectPluginAway();
    await text.type("b", 1);
    await text.expectText("abone\n");
    await text.expectEditable();
    await text.expectSaid("Changed");
    // Going to a line needs the plugin.
    await app.runTime();
    await text.expectPluginBack();
    await text.goToLine(1);
    await text.expectPlace("1", 1);
    await text.saveNow();
    await core.killPlugin("text-editor");
    // Written or not, the text is there, and the next save writes it.
    expect(["one\n", "abone\n"]).toContain(readEdited(FILE));
    await expect
      .poll(async () => {
        await text.rest();
        if (readEdited(FILE) !== "abone\n" && (await text.save.isEnabled())) await text.saveNow();
        return readEdited(FILE);
      })
      .toBe("abone\n");
    await text.expectText("abone\n");
  } finally {
    await core.kill();
  }
});

test("another program's change is not overwritten: the user takes it", async ({ page, request }) => {
  const { text } = await edit(page);
  await text.type("X", 0);
  await expectKept(request, "Xone\ntwo\n");
  writeEdited(FILE, "theirs\n");
  await text.saveNow();
  await text.expectNote(CHANGED, "Load the new version", "Keep my text");
  await text.answer("Load the new version");
  await text.expectEditable("theirs\n");
  await expectNothingKept(request);
});

test("another program's change is not overwritten: the user keeps their text", async ({ page, request }) => {
  const { text } = await edit(page);
  await text.type("X", 0);
  await expectKept(request, "Xone\ntwo\n");
  writeEdited(FILE, "theirs\n");
  await text.saveNow();
  await text.expectNote(CHANGED);
  await text.answer("Keep my text");
  expect(readEdited(FILE)).toBe("theirs\n");
  await text.saveNow();
  await expectFile("Xone\ntwo\n");
});

test("a file that is gone is written again by the save", async ({ page, request }) => {
  const { text } = await edit(page);
  await text.type("X", 0);
  await expectKept(request, "Xone\ntwo\n");
  deleteEdited(FILE);
  await text.saveNow();
  await expectFile("Xone\ntwo\n");
});

test("the text has no frame with the focus and stays where it is, while the fields keep theirs", async ({
  page,
}) => {
  const { text } = await edit(page);
  const bare = async () => {
    await expect(text.area).toHaveCSS("outline-style", "none");
    await expect(text.area).toHaveCSS("box-shadow", "none");
    return text.area.boundingBox();
  };
  await text.openFind();
  await text.expectFindFramed();
  const without = await bare();
  // By the keyboard, which is when a ring would show.
  await page.keyboard.press("Tab");
  await text.goTo(0);
  await expect(text.area).toBeFocused();
  expect(await bare()).toEqual(without);
});

test("a found place is marked while the focus is in the field, wherever it is and however the rows change", async ({
  page,
}) => {
  const words = Array.from({ length: 40 }, (_, at) => `word${at}`).join(" ");
  const lines = Array.from({ length: 200 }, (_, at) => `${at} ${words}`);
  lines[150] = `150 ${words} the needle that is found ${words}`;
  const { text } = await edit(page, `${lines.join("\n")}\n`);
  const found = "needle that is found";
  await text.openFind();
  await text.find("needle that is found");
  await text.expectMarkInSight(found);
  // It goes with the text.
  const before = await text.mark.boundingBox();
  await text.scrollBy(30);
  await expect.poll(async () => (await text.mark.boundingBox())?.y).toBeCloseTo((before?.y ?? 0) - 30, 0);
  // The keyboard of a phone takes room from below, and a window becomes narrower.
  const size = page.viewportSize() ?? { width: 0, height: 0 };
  await page.setViewportSize({ width: size.width, height: Math.round(size.height * 0.55) });
  await text.expectMarkInSight(found);
  await page.setViewportSize({ width: Math.round(size.width * 0.9), height: size.height });
  await text.expectMarkInSight(found);
  await text.switchWrap();
  await text.find();
  await text.expectMarkInSight(found);
  await text.closeFind();
  await expect(text.mark).toHaveCount(0);
});

test("all found places in sight are marked, after scrolling and after every change of the text", async ({
  page,
}) => {
  const line = "one word of it\n";
  const { text } = await edit(page, line.repeat(3000));
  await text.openFind();
  await text.find("WORD");
  await text.expectMarkInSight("word");
  await text.expectAllRowsMarked();
  await text.scrollBy(20_000);
  await text.expectAllRowsMarked();
  // Only what is near is drawn.
  expect(await text.matches.count()).toBeLessThan(1000);
  await text.scrollBy(-20_000);
  await text.type("word ", 0);
  await expect(text.mark).toHaveCount(0);
  // The new one at the start of the first row, and the old one further on in it.
  const [first, second, third] = await text.marksInSight();
  expect(second?.y).toBe(first?.y);
  expect(second?.x).toBeGreaterThan(first?.x ?? 0);
  expect(third?.y).toBeGreaterThan(second?.y ?? 0);
  await text.closeFind();
  await expect(text.matches).toHaveCount(0);
});

test("the mark of a found place goes with the first letter that is typed, and lets the pointer through", async ({
  page,
}) => {
  const { text } = await edit(page, "one two\nthree\n");
  await text.openFind();
  await text.find("two");
  await text.expectMarkInSight("two");
  const mark = await text.mark.boundingBox();
  await page.mouse.click((mark?.x ?? 0) + 2, (mark?.y ?? 0) + 2);
  await expect(text.area).toBeFocused();
  await expect(text.mark).toHaveCount(0);
  await text.find();
  await text.expectMarkInSight("two");
  await text.type("X");
  await expect(text.mark).toHaveCount(0);
});

test("a file of a read-only root is only read, which is said before anybody types", async ({ page }) => {
  const file = join(SMOKE_ROOT, "protected.txt");
  writeFileSync(file, "fixed\n");
  try {
    await openEditor(page, "/archive", "protected.txt");
    const text = new TextEditorPage(page, "protected.txt");
    await text.expectNote("This file cannot be changed here.");
    await expect(text.read).toBeVisible();
    await expect(text.area).toBeHidden();
    await expect(text.save).toBeDisabled();
  } finally {
    rmSync(file);
  }
});

test("unsaved changes of a file that cannot be written any more are there to be read and discarded", async ({
  page,
  request,
}) => {
  const file = join(SMOKE_ROOT, "protected.txt");
  writeFileSync(file, "fixed\n");
  try {
    await keepTyped(request, { rootId: "archive", segments: ["protected.txt"] }, "fixed\n", "X");
    await openEditor(page, "/archive", "protected.txt");
    const text = new TextEditorPage(page, "protected.txt");
    await text.expectNote(
      /^This file cannot be changed here\. The unsaved changes from .+ are kept\.$/,
      "Discard",
    );
    await text.expectText("Xfixed\n");
    await text.expectReadOnly();
    await text.answer("Discard");
    await expect(text.read).toBeVisible();
    await expectNothingKept(request);
    expect(readFileSync(file, "utf8")).toBe("fixed\n");
  } finally {
    rmSync(file);
  }
});

test("a file of 256 KiB is edited, and one byte more is only read", async ({ page }) => {
  const whole = `${"a".repeat(63)}\n`.repeat(4096);
  const { app, text } = await edit(page, whole);
  await text.type("X", 0);
  await text.saveNow();
  await expectFile(`X${whole}`);
  await text.expectSaid("Saved");
  await closeTab(app, text, true);
  await openEditor(page, "/work/lines", FILE);
  await text.expectNote("The file is larger than 256 KiB. It can only be read.");
  await expect(text.read).toBeVisible();
  await expect(text.save).toBeDisabled();
});

const openReplace = (text: TextEditorPage) => text.openReplace(isPhone() ? "switch" : "keys");

async function openViewer(app: FdashApp): Promise<void> {
  if (isPhone()) {
    await app.openSingle("/");
    await app.single.goTo("/work/lines");
    await app.single.tapRow(FILE);
    return;
  }
  await app.open("/");
  await app.left.goTo("/work/lines");
  await app.left.expectFocused();
  await app.left.cursorTo(FILE);
  await app.left.list.press("F3");
}

async function editInPlaceOfViewer(app: FdashApp): Promise<void> {
  if (isPhone()) {
    await app.single.longPressTab(FILE);
    await app.menus.choose(`Tab ${FILE}`, "Open with…");
    await app.viewers.choose(FILE, "Text editor");
    return;
  }
  await app.left.cursorTo(FILE);
  await app.left.list.press("F4");
}

test("a search shows the first match while it is typed and Enter goes to the second, as in the viewer", async ({
  page,
}) => {
  writeEdited(FILE, "one two one\n");
  const app = new FdashApp(page);
  const text = new TextEditorPage(page, FILE);
  const search = async () => {
    await text.openFind();
    await text.typeFind("one");
    await expect(text.screen.root).toContainText("1 of 2");
    await text.find();
    await expect(text.screen.root).toContainText("2 of 2");
  };
  await openViewer(app);
  await search();
  await editInPlaceOfViewer(app);
  await text.expectEditable("one two one\n");
  await search();
});

test("the marked match is replaced, then all of them, which one undo takes back", async ({
  page,
  request,
}) => {
  const { text } = await edit(page, "one two one\none 😀\n");
  await openReplace(text);
  await text.find("one");
  await text.replaceWith.fill("one and one");
  // The first was gone to as it was typed, and Enter went on to the second.
  await text.replace.click();
  const once = "one two one and one\none 😀\n";
  await text.expectText(once);
  await text.expectSaid("Changed");
  await text.expectMarkInSight("one");
  await text.replaceAll.click();
  await text.expectReplaced("4");
  const all = once.replaceAll("one", "one and one");
  await text.expectText(all);
  await expectKept(request, all);
  await button(text, "Undo").click();
  await text.expectText(once);
  await button(text, "Redo").click();
  await text.saveNow();
  await expectFile(all);
  await text.find("😀");
  await text.replaceWith.fill("");
  await text.replaceWith.press("Enter");
  await text.expectText(all.replace("😀", ""));
});

test("20,000 matches in the largest file are replaced, saved and taken back in one step", async ({
  page,
  request,
}) => {
  const line = "line x       \n";
  const whole = line.repeat(18_000) + "x".repeat(2000);
  const { text } = await edit(page, whole);
  await openReplace(text);
  await text.find("x");
  await text.replaceWith.fill("yz");
  const replaced = whole.replaceAll("x", "yz");
  let started = Date.now();
  await text.replaceAll.click();
  await text.expectReplaced("20,000");
  const replacing = Date.now() - started;
  await expectKept(request, replaced);
  started = Date.now();
  await text.saveNow();
  await expectFile(replaced);
  const saving = Date.now() - started;
  await text.expectSaid("Saved");
  started = Date.now();
  await button(text, "Undo").click();
  await expect(button(text, "Redo")).toBeEnabled();
  await text.expectText(whole);
  const undoing = Date.now() - started;
  test.info().annotations.push({
    type: "time",
    description: `replaced in ${replacing} ms, saved in ${saving} ms, undone in ${undoing} ms`,
  });
  await expect(button(text, "Undo")).toBeDisabled();
});

test("what another window edits cannot be replaced in this one", async ({ page, browser, request }) => {
  const { text } = await edit(page);
  await text.type("X", 0);
  // Until the core has it, another window would find nothing that is edited.
  await expectKept(request, "Xone\ntwo\n");
  // With tabs of its own: a window of the same browser would open with those that happen to be stored by now.
  const beside = await browser.newContext();
  const other = await beside.newPage();
  await openEditor(other, "/work/lines", FILE);
  const there = new TextEditorPage(other, FILE);
  await there.expectReadOnly();
  await openReplace(there);
  await there.find("one");
  await there.replaceWith.fill("1");
  await expect(there.replace).toBeDisabled();
  await expect(there.replaceAll).toBeDisabled();
  await beside.close();
});
