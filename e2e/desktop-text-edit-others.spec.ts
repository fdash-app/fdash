import type { Page } from "@playwright/test";
import { expectKept, expectNothingKept, readEdited, writeEdited } from "./fixtures/edited-files.ts";
import { OwnCore } from "./fixtures/own-core.ts";
import { expect, test } from "./fixtures/test.ts";
import { enableEditor } from "./fixtures/work-root.ts";
import { AccessibilityScan } from "./pages/accessibility-scan.ts";
import { EditedText } from "./pages/edited-text.ts";
import { FdashApp } from "./pages/fdash-app.ts";
import { goWithoutQuestion, stayInsteadOfReload } from "./pages/leaving.ts";

/**
 * What a user typed is in the file or offered still, whatever ends in between, and nobody else's change is overwritten unasked
 * (ADR-0061).
 */
const FILE = "a.lines";
const CHANGED = "Another program changed the file.";
const AWAY = "fdash cannot be reached. What you type is only in this window until it is.";

test.beforeEach(({ request }) => enableEditor(request));

async function openIn(app: FdashApp, page: Page, path = "/"): Promise<EditedText> {
  await app.open(path);
  await app.left.goTo("/work/lines");
  await app.left.expectFocused();
  await app.left.cursorTo(FILE);
  await app.left.list.press("F4");
  return new EditedText(page, FILE);
}

async function edit(page: Page, content = "one\ntwo\n") {
  writeEdited(FILE, content);
  const app = new FdashApp(page);
  const text = await openIn(app, page);
  await text.expectEditable(content);
  return { app, text };
}

const expectFile = (text: string) => expect.poll(() => readEdited(FILE)).toBe(text);

test("a page that is loaded again in the middle of a word goes on with it", async ({ page, request }) => {
  const { text } = await edit(page);
  await text.type("w", 0);
  await expectKept(request, "wone\ntwo\n");
  // The core has not got these yet: the page gives them to it as it goes.
  await text.type("or");
  await goWithoutQuestion(page, async () => {
    await page.reload();
  });
  await text.expectEditable("worone\ntwo\n");
  await text.expectNoNote();
  await text.type("d ");
  await expectKept(request, "word one\ntwo\n");
  await text.press("Control+Z");
  await text.expectText("worone\ntwo\n");
});

test("without a connection the text is only in the page, which says so and asks before it goes", async ({
  page,
  request,
}) => {
  writeEdited(FILE, "one\n");
  const app = new FdashApp(page);
  const connection = await app.traffic.interceptEverything();
  const text = await openIn(app, page);
  await text.expectEditable("one\n");
  await text.type("a", 0);
  await expectKept(request, "aone\n");
  await connection.lose();
  await text.type("b");
  await text.rest();
  await text.expectNote(AWAY);
  await stayInsteadOfReload(page);
  await text.type("c");
  connection.restore();
  await expect
    .poll(async () => {
      await text.rest();
      return text.hasNote(AWAY);
    })
    .toBe(false);
  await expectKept(request, "abcone\n");
  await text.saveNow();
  await expectFile("abcone\n");
});

test("what was typed outlives a core that is killed, before and during a save", async ({ page }) => {
  writeEdited(FILE, "one\n");
  const core = await OwnCore.start();
  try {
    const app = new FdashApp(page);
    const text = await openIn(app, page, core.origin);
    await text.expectEditable("one\n");
    await text.type("a", 0);
    await text.rest();
    await core.kill();
    await text.type("b");
    await text.rest();
    await text.expectNote(AWAY);
    await core.startAgain();
    await expect
      .poll(async () => {
        await text.rest();
        return text.hasNote(AWAY);
      })
      .toBe(false);
    await text.expectText("abone\n");
    await text.expectEditable();
    // Killed as soon as the save was asked for: it is written or it is not, and the text is there either way.
    await text.saveNow();
    await core.kill();
    expect(["one\n", "abone\n"]).toContain(readEdited(FILE));
    await core.startAgain();
    await expect
      .poll(async () => {
        await text.rest();
        if (readEdited(FILE) !== "abone\n" && (await text.button("Save now").isEnabled()))
          await text.saveNow();
        return readEdited(FILE);
      })
      .toBe("abone\n");
    await text.expectText("abone\n");
  } finally {
    await core.kill();
  }
});

test("a second window only reads until it is told to edit here", async ({ page, context, request }) => {
  const { text } = await edit(page);
  await text.type("A", 0);
  await expectKept(request, "Aone\ntwo\n");
  const other = await context.newPage();
  const second = await openIn(new FdashApp(other), other);
  await second.expectNote("Another tab or window edits this file.", "Edit here");
  await second.expectText("Aone\ntwo\n");
  await second.expectReadOnly();
  await second.answer("Edit here");
  await second.expectEditable("Aone\ntwo\n");
  await text.expectNote("Another tab or window edits this file.", "Edit here");
  await text.expectReadOnly();
  await second.type("B", 1);
  await second.saveNow();
  await expectFile("ABone\ntwo\n");
  await text.expectText("ABone\ntwo\n");
  await text.expectEditable();
});

test("another program's change is not overwritten: the user takes it", async ({ page, request }) => {
  const { text } = await edit(page);
  await text.type("X", 0);
  await expectKept(request, "Xone\ntwo\n");
  writeEdited(FILE, "theirs\n");
  await text.saveNow();
  await text.expectNote(CHANGED, "Load the new version", "Keep my text");
  expect(readEdited(FILE)).toBe("theirs\n");
  await text.answer("Load the new version");
  await text.expectEditable("theirs\n");
  await text.expectNoNote();
  await expect(text.area).toBeFocused();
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
  await text.expectEditable("Xone\ntwo\n");
  await text.expectNoNote();
  expect(readEdited(FILE)).toBe("theirs\n");
  await text.saveNow();
  await expectFile("Xone\ntwo\n");
});

test("a change between a save and the next letter: the page asks before the letters are lost", async ({
  page,
}) => {
  const { text } = await edit(page);
  await text.type("X", 0);
  await text.saveNow();
  await expectFile("Xone\ntwo\n");
  await text.expectState("editing");
  writeEdited(FILE, "theirs\n");
  await text.type("Y");
  await text.expectNote(CHANGED, "Keep my text");
  await text.type("Z");
  await stayInsteadOfReload(page);
  await text.expectText("XYZone\ntwo\n");
  expect(readEdited(FILE)).toBe("theirs\n");
  await text.answer("Keep my text");
  await text.expectNoNote();
  await text.saveNow();
  await expectFile("XYZone\ntwo\n");
});

test("a tab with unsaved changes asks as it closes, and each answer does what it says", async ({
  page,
  request,
}) => {
  const { app, text } = await edit(page);
  const again = async () => {
    await app.left.expectFocused();
    await app.left.list.press("F4");
  };
  await text.type("A", 0);
  await text.closeTab();
  await text.answerClosing("Keep for later");
  await expect(text.screen.root).toBeHidden();
  await expectKept(request, "Aone\ntwo\n");

  await again();
  await text.expectNote(/^Here are unsaved changes from .+\./, "Continue", "Discard");
  await text.expectText("Aone\ntwo\n");
  await text.answer("Continue");
  await text.expectEditable();
  await text.type("B", 1);
  await text.closeTab();
  await text.answerClosing("Save");
  await expect(text.screen.root).toBeHidden();
  await expectFile("ABone\ntwo\n");
  await expectNothingKept(request);

  await again();
  await text.expectEditable("ABone\ntwo\n");
  await text.type("C", 0);
  await text.closeTab();
  await text.answerClosing("Discard");
  await expect(text.screen.root).toBeHidden();
  await expectNothingKept(request);
  expect(readEdited(FILE)).toBe("ABone\ntwo\n");
});

for (const scheme of ["light", "dark"] as const)
  test(`a text to edit and what is said above it have no accessibility violation in the ${scheme} theme`, async ({
    page,
    request,
  }, info) => {
    await page.emulateMedia({ colorScheme: scheme });
    const { app, text } = await edit(page);
    await app.expectColours(scheme);
    await text.type("X", 0);
    const scan = new AccessibilityScan(page, info);
    await scan.expectNoViolations("text to edit");
    await expectKept(request, "Xone\ntwo\n");
    writeEdited(FILE, "theirs\n");
    await text.saveNow();
    await text.expectNote(CHANGED);
    await scan.expectNoViolations("changed by another program");
  });
