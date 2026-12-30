import { expectKept, expectNothingKept, readEdited, writeEdited } from "./fixtures/edited-files.ts";
import { expect, test } from "./fixtures/test.ts";
import { enableEditor } from "./fixtures/work-root.ts";
import { EditedText } from "./pages/edited-text.ts";
import { FdashApp } from "./pages/fdash-app.ts";
import { goWithoutQuestion } from "./pages/leaving.ts";

/** A text is edited on a phone: what fdash says above it fits and is answered with a finger, and nothing typed is lost (ADR-0061). */
const FILE = "a.lines";
const CHANGED = "Another program changed the file.";

test.beforeEach(async ({ page, request }) => {
  await enableEditor(request);
  writeEdited(FILE, "one\ntwo\n");
  const app = new FdashApp(page);
  await app.openSingle();
  await app.single.goTo("/work/lines");
  await app.single.tapRow(FILE);
  await app.single.longPressTab(FILE);
  await app.menus.choose(`Tab ${FILE}`, "Open with…");
  await app.viewers.choose(FILE, "Line editor");
  await new EditedText(page, FILE).expectEditable("one\ntwo\n");
});

test("what is typed on a phone is kept over a reload and saved", async ({ page, request }) => {
  const text = new EditedText(page, FILE);
  await text.goTo(0);
  await text.compose("w", "wo");
  await text.commit("wo");
  await expectKept(request, "woone\ntwo\n");
  await goWithoutQuestion(page, async () => {
    await page.reload();
  });
  await text.expectEditable("woone\ntwo\n");
  await text.expectNoNote();
  await text.saveNow();
  await expect.poll(() => readEdited(FILE)).toBe("woone\ntwo\n");
  await expectNothingKept(request);
});

test("another program's change is said above the text, and a finger answers it", async ({
  page,
  request,
}) => {
  const text = new EditedText(page, FILE);
  await text.type("X", 0);
  await expectKept(request, "Xone\ntwo\n");
  writeEdited(FILE, "theirs\n");
  await text.saveNow();
  await text.expectNote(CHANGED, "Load the new version", "Keep my text");
  await text.expectNoteFits("Load the new version", "Keep my text");
  await text.button("Keep my text").tap();
  await text.expectNoNote();
  await text.expectText("Xone\ntwo\n");
  expect(readEdited(FILE)).toBe("theirs\n");
  await text.saveNow();
  await expect.poll(() => readEdited(FILE)).toBe("Xone\ntwo\n");
});

test("a tab with unsaved changes asks in a sheet as it closes", async ({ page, request }) => {
  const text = new EditedText(page, FILE);
  const app = new FdashApp(page);
  await text.type("X", 0);
  await expectKept(request, "Xone\ntwo\n");
  await app.single.closeTabButton(FILE).tap();
  await text.answerClosing("Save");
  await expect(text.screen.root).toBeHidden();
  await expect.poll(() => readEdited(FILE)).toBe("Xone\ntwo\n");
  await expectNothingKept(request);
});
