import type { Page } from "@playwright/test";
import { deleteFacts, FACTS_SAMPLES, writeFacts, writeFactsFiles } from "./fixtures/facts-files.ts";
import { expect, test } from "./fixtures/test.ts";
import { AccessibilityScan } from "./pages/accessibility-scan.ts";
import { DescribedScreen } from "./pages/described-screen.ts";
import { DetachedWindow } from "./pages/detached-window.ts";
import { FdashApp } from "./pages/fdash-app.ts";
import { waitFrames } from "./pages/frames.ts";
import { WindowFocus } from "./pages/window-focus.ts";

/**
 * A viewer whose plugin describes a screen (ADR-0060) behaves as one with a page: `tooling/sample-screens` has "Facts", and
 * "Plain facts", which shows the same screen without saying in its manifest what it reads. Both are there in TypeScript and in Rust.
 */
type Ending = (typeof FACTS_SAMPLES)[number]["ending"];

async function showList(app: FdashApp, ending: Ending): Promise<void> {
  await app.open();
  await app.left.goTo(`/work/${ending}`);
  await app.left.expectFolder(ending);
}

/** Opens a file with F3, beside the list. */
async function view(app: FdashApp, page: Page, name: string): Promise<DescribedScreen> {
  await app.left.expectFocused();
  await app.left.cursorTo(name);
  await app.left.list.press("F3");
  const facts = new DescribedScreen(page, name);
  await expect(facts.root).toBeVisible();
  return facts;
}

for (const { language, plugin, ending } of FACTS_SAMPLES) {
  test.describe(`written in ${language}`, () => {
    const [A, B, C] = [`a.${ending}`, `b.${ending}`, `c.${ending}`];
    /** Where the app asks the core to open it. */
    const FACTS_SCREEN = `/plugins/${plugin}/screens/${plugin}.facts`;

    async function openList(page: Page): Promise<FdashApp> {
      const app = new FdashApp(page);
      writeFactsFiles(ending);
      await showList(app, ending);
      return app;
    }

    test("F3 opens it beside the list, keys step through the files, and F3 goes back", async ({
      page,
    }, info) => {
      const app = await openList(page);
      const facts = await view(app, page, B);
      await app.tabMoves.expectNames(app.left.tabs, [ending]);
      await app.tabMoves.expectNames(app.right.tabs, ["Roots", B]);
      await facts.expectText(`${B}, 10 bytes`);
      await facts.expectText("It begins with: The second");
      await facts.expectText("File 2 of 3");
      await new AccessibilityScan(page, info).expectNoViolations("the screen of a viewer");

      await facts.pressKeys("PageDown");
      const last = new DescribedScreen(page, C);
      await last.expectText("It begins with: 3rd");
      await last.expectText("File 3 of 3");
      await expect(last.button("Next")).toBeDisabled();
      await app.tabMoves.expectNames(app.right.tabs, ["Roots", C]);
      await app.left.expectCursor(C);

      // Each press is taken, also while the step before it is on its way.
      await last.pressKeys("PageUp", "PageUp");
      const first = new DescribedScreen(page, A);
      await first.expectText("File 1 of 3");
      await expect(first.button("Previous")).toBeDisabled();

      await first.pressKeys("F3");
      await app.left.expectFocused();
      await app.left.expectCursor(A);
      await expect(first.root).toBeVisible();
      await view(app, page, A);
      await first.pressKeys("Escape");
      await expect(first.root).toBeHidden();
      await app.left.expectFocused();
    });

    test("a held key goes on through the files and ends at the last", async ({ page }) => {
      const app = await openList(page);
      const facts = await view(app, page, A);
      await facts.expectText("File 1 of 3");
      await facts.holdKey("PageDown", async () => {
        await new DescribedScreen(page, C).expectText("File 3 of 3");
      });
    });

    test("the Enter that opened it from the list repeats nothing in it", async ({ page }) => {
      const app = await openList(page);
      await app.left.expectFocused();
      await app.left.cursorTo(B);
      const facts = new DescribedScreen(page, B);
      const opening = await app.traffic.holdRequests(FACTS_SCREEN);
      await facts.holdKey("Enter", async () => {
        await opening.expectHeld();
        // Nor does it press anything while the screen is on its way.
        await app.viewers.expectFocusInside(B);
        await waitFrames(page, 20);
        await app.viewers.expectFocusInside(B);
        await opening.release();
        await expect(facts.button("Previous")).toBeFocused();
        await waitFrames(page, 20);
      });
      await facts.expectText("File 2 of 3");
    });

    test("Tab goes to the other panel and back, but goes on from a field", async ({ page }) => {
      const app = await openList(page);
      const facts = await view(app, page, A);
      await facts.expectText("File 1 of 3");
      await facts.pressKeys("Tab");
      await app.left.expectFocused();
      await app.left.list.press("Tab");
      await facts.pressKeys("PageDown");
      await new DescribedScreen(page, B).expectText("File 2 of 3");
    });

    test("what it saves is there after a reload, and is forgotten with the next file", async ({ page }) => {
      const app = await openList(page);
      const facts = await view(app, page, A);
      await facts.field("Note").fill("About the first");
      await facts.expectSaved("About the first");
      await app.history.reload();
      await expect(facts.field("Note")).toHaveValue("About the first");
      await facts.button("Next").click();
      const next = new DescribedScreen(page, B);
      await expect(next.field("Note")).toHaveValue("");
    });

    test("it follows its list: another order, and files that are deleted", async ({ page }) => {
      const app = await openList(page);
      const facts = await view(app, page, A);
      await facts.expectText("File 1 of 3");
      await app.left.sortBy("Size");
      await app.left.expectSortedBy("Size", "asc");
      await facts.expectText("File 2 of 3");
      // The plugin hears of it by itself; the list looks again when the window is used again.
      const focus = new WindowFocus(page);
      await focus.lose();
      deleteFacts(A);
      await facts.expectText("Problem: notFound");
      await focus.regain();
      await expect(app.left.row(A)).toBeHidden();
      await facts.expectText("File 2 of 3");
      await facts.button("Next").click();
      await new DescribedScreen(page, B).expectText("File 2 of 2");
    });

    test("the other viewer of the same file shows the same, with no word in its manifest on what it reads", async ({
      page,
    }) => {
      const app = await openList(page);
      // Bytes that are no text: the word in the manifest of the first one is wrong for them.
      writeFacts(B, new Uint8Array([0xff, 0xfe, 0, 0x41, 0]));
      const facts = await view(app, page, B);
      await facts.expectText(`${B}, 5 bytes`);
      await facts.expectText("File 2 of 3");
      const shown = await facts.root.textContent();
      await app.viewers.switchViewer(B);
      await app.viewers.choose(B, "Plain facts");
      await facts.expectText("File 2 of 3");
      await expect(facts.root).toHaveText(shown ?? "");
      await app.viewers.switchViewer(B);
      await expect(app.viewers.openWith(B)).toContainText("Facts");
    });

    test("what it saved stays with the other viewer of the same screen, also after a reload", async ({
      page,
    }) => {
      const app = await openList(page);
      const facts = await view(app, page, B);
      await facts.field("Note").fill("Mine");
      await facts.expectSaved("Mine");
      await app.viewers.switchViewer(B);
      await app.viewers.choose(B, "Plain facts");
      await expect(facts.field("Note")).toHaveValue("Mine");
      await app.history.reload();
      await expect(facts.field("Note")).toHaveValue("Mine");
    });

    test("a file that is gone does not block the way to those after it", async ({ page }) => {
      const app = await openList(page);
      const facts = await view(app, page, A);
      await facts.expectText("File 1 of 3");
      // Next is the first button that can be pressed, but the focus is not on it only because Previous is off.
      await expect(facts.root).toBeFocused();
      deleteFacts(B);
      await facts.pressKeys("PageDown");
      const gone = new DescribedScreen(page, B);
      await gone.expectText("Problem: notFound");
      await gone.pressKeys("PageDown");
      await new DescribedScreen(page, C).expectText("It begins with: 3rd");
    });

    test("a file that is gone when it is opened again says so, and shows once it is back", async ({
      page,
    }) => {
      const app = await openList(page);
      const facts = await view(app, page, A);
      await facts.expectText("File 1 of 3");
      deleteFacts(A);
      await app.history.reload();
      await facts.expectText("Problem: notFound");
      writeFacts(A, "Again");
      await facts.expectText("It begins with: Again");
    });

    test("a file that is gone when it is opened again leads to those around it", async ({ page }) => {
      const app = await openList(page);
      const facts = await view(app, page, B);
      await facts.expectText("File 2 of 3");
      deleteFacts(B);
      await app.history.reload();
      await facts.expectText("Problem: notFound");
      await facts.expectText("File 2 of 3");
      await facts.button("Next").click();
      const next = new DescribedScreen(page, C);
      await next.expectText("It begins with: 3rd");
      // The one that is gone is in the list no more.
      await next.expectText("File 2 of 2");
    });

    test("it says that it opens only when that takes long", async ({ page }) => {
      const app = await openList(page);
      const opening = await app.traffic.holdRequests(FACTS_SCREEN);
      const facts = await view(app, page, A);
      await opening.expectHeld();
      await expect(facts.root).not.toContainText("Opening");
      await page.clock.runFor(1_000);
      await facts.expectText("Opening");
      await opening.release();
      await facts.expectText("File 1 of 3");
      await expect(facts.root).not.toContainText("Opening");
    });

    test("it is seen only when the content of the file says that it is the right viewer", async ({
      page,
    }) => {
      const app = await openList(page);
      const probe = await app.traffic.holdRequests("/fs/hints");
      const facts = await view(app, page, A);
      await probe.expectHeld();
      await expect(facts.root).not.toContainText(`${A}, 5 bytes`);
      await probe.release();
      await facts.expectText(`${A}, 5 bytes`);
      await facts.expectText("File 1 of 3");
    });

    test("without a connection its buttons rest and it says so, and it goes on when that is back", async ({
      page,
    }) => {
      const app = new FdashApp(page);
      writeFactsFiles(ending);
      const connection = await app.traffic.interceptEverything();
      await showList(app, ending);
      const facts = await view(app, page, A);
      await facts.expectText("File 1 of 3");
      await connection.lose();
      await facts.expectCut(true);
      await facts.expectResting("Next");
      await facts.expectText("It begins with: First");
      connection.restore();
      await facts.expectCut(false);
      await facts.button("Next").click();
      await new DescribedScreen(page, B).expectText("File 2 of 3");
    });

    test("what it says for long without a connection covers no field at the end", async ({ page }) => {
      const app = new FdashApp(page);
      writeFactsFiles(ending);
      const connection = await app.traffic.interceptEverything();
      await showList(app, ending);
      const facts = await view(app, page, A);
      const note = facts.field("Note");
      await note.fill("Before");
      await facts.endBelow(note);
      await connection.lose();
      await facts.expectCut(true);
      await facts.expectWordsBelow("fdash cannot be reached.", note);
      await note.press("End");
      await note.pressSequentially(" and after");
      connection.restore();
      await facts.expectCut(false);
      await expect(note).toHaveValue("Before and after");
      await facts.expectSaved("Before and after");
    });

    test.describe("in real time", () => {
      test.use({ realClock: true });

      test("it moves to a window of its own with its note, steps there, and comes back", async ({ page }) => {
        const app = await openList(page);
        const facts = await view(app, page, A);
        await facts.field("Note").fill("About the first");
        const window = await DetachedWindow.openFromHeader(app, page, A);
        const inWindow = new DescribedScreen(window.page, A);
        await expect(inWindow.field("Note")).toHaveValue("About the first");
        await inWindow.expectText("File 1 of 3");
        await inWindow.button("Next").click();
        const next = new DescribedScreen(window.page, B);
        await next.expectText("It begins with: The second");
        await window.attachBack(B);
        await new DescribedScreen(page, B).expectText("File 2 of 3");
      });

      test("it goes on by itself after its plugin ended, with what was typed", async ({ page }) => {
        const app = await openList(page);
        const facts = await view(app, page, A);
        await facts.field("Note").fill("Kept");
        await facts.expectSaved("Kept");
        await facts.expectText("Opened before: 0");
        await facts.button("End the plugin").click();
        await facts.expectAgain("Opened before: 1");
        await expect(facts.field("Note")).toHaveValue("Kept");
        await facts.button("Next").click();
        const next = new DescribedScreen(page, B);
        await next.expectText("File 2 of 3");
        await app.viewers.close(B);
      });

      test("what it shows stays when it cannot be opened again, with Retry below it and what is typed meanwhile", async ({
        page,
      }) => {
        const app = await openList(page);
        const facts = await view(app, page, A);
        await facts.expectText("Opened before: 0");
        const opening = await app.traffic.failRequests(FACTS_SCREEN, "PLUGIN_ERROR");
        await facts.button("End the plugin").click();
        await facts.expectText("This screen cannot go on.");
        await facts.expectText("It begins with: First");
        await facts.expectResting("Next");
        await facts.field("Note").fill("Typed meanwhile");
        await opening.restore();
        await facts.button("Retry").click();
        await facts.expectAgain("Opened before: 1");
        await expect(facts.root).not.toContainText("This screen cannot go on.");
        await expect(facts.field("Note")).toHaveValue("Typed meanwhile");
        await facts.expectSaved("Typed meanwhile");
      });
    });
  });
}
