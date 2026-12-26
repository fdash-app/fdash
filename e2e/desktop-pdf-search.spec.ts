import type { Page } from "@playwright/test";
import { type PdfPage, writePdf } from "./fixtures/pdf-files.ts";
import { expect, test } from "./fixtures/test.ts";
import { AccessibilityScan } from "./pages/accessibility-scan.ts";
import { FdashApp } from "./pages/fdash-app.ts";
import { PdfText } from "./pages/pdf-text.ts";
import { PdfViewerPage } from "./pages/pdf-viewer.ts";

/** "Find" in the PDF viewer: over all pages, marked on the page, with the keys of the text viewer. */
const FILE = "search.pdf";

/** 40 pages; "lantern" is on the first, the 30th (twice) and the last one. */
const REPORT: readonly PdfPage[] = Array.from({ length: 40 }, (_, index) => {
  const number = index + 1;
  const lines = [`Sheet ${String(number)}`, "Meadow"];
  if (number === 1 || number === 40) lines.push("The Lantern hangs");
  if (number === 30) lines.push("One lantern, two lanterns", "over the wooden", "bridge of the har-", "bour");
  return { lines };
});

async function view(page: Page, pages = REPORT, look: Parameters<typeof writePdf>[3] = {}) {
  writePdf("pdf", FILE, pages, look);
  const app = new FdashApp(page);
  await app.open();
  await app.left.goTo("/work/pdf");
  await app.left.cursorTo(FILE);
  await app.left.list.press("F3");
  await app.viewers.expectOpen(FILE, "PDF viewer");
  const viewer = new PdfViewerPage(page, FILE);
  await viewer.expectDrawn(1);
  return { app, viewer, text: new PdfText(page, viewer) };
}

test("Find goes through the matches of all pages, marks and counts them, and selects the last one", async ({
  page,
}, info) => {
  const { viewer, text } = await view(page);
  await viewer.press("Control+f");
  const { row, field, outcome, button } = viewer.find;
  await expect(field).toBeFocused();
  await field.fill("lantern");
  await expect(outcome).toHaveText("1 of 4");
  await viewer.expectMarked({ current: ["Lantern"], found: [] });
  await new AccessibilityScan(page, info).expectNoViolations("Find in the PDF viewer");

  // On a page that was never near the view.
  await field.press("Enter");
  await expect(outcome).toHaveText("2 of 4");
  await expect(viewer.position).toHaveText("Page 30 of 40");
  await viewer.expectDrawn(30);
  await viewer.expectMarked({ current: ["lantern"], found: ["lantern"] });
  await viewer.button("Zoom in").click();
  await viewer.expectDrawn(30);
  await viewer.expectMarked({ current: ["lantern"], found: ["lantern"] });

  await button("Previous").click();
  await expect(outcome).toHaveText("1 of 4");
  await field.press("Shift+Enter");
  await expect(outcome).toHaveText("4 of 4");
  await expect(viewer.position).toHaveText("Page 40 of 40");
  await button("Match case").click();
  await expect(outcome).toHaveText("1 of 2");

  await field.press("Escape");
  await expect(row).toBeHidden();
  expect(await text.selected()).toBe("lantern");
  await viewer.expectMarked({ current: [], found: [] });
  // The keys are those of the pages again.
  await viewer.press("Home");
  await expect(viewer.position).toHaveText("Page 1 of 40");
});

test("Find takes a line end for a space, and a word broken at one for whole", async ({ page }) => {
  const { viewer } = await view(page);
  await viewer.button("Find").click();
  const { field, outcome } = viewer.find;
  await field.fill("wooden bridge");
  await expect(outcome).toHaveText("1 of 1");
  await viewer.expectMarked({ current: ["woodenbridge"], found: [] });
  await field.fill("harbour");
  await expect(outcome).toHaveText("1 of 1");
  await viewer.expectMarked({ current: ["har-bour"], found: [] });
});

test("Find says when there is nothing, and Escape closes only it first", async ({ page }) => {
  const { app, viewer } = await view(page);
  await viewer.button("Find").click();
  await viewer.find.field.fill("elephant");
  await expect(viewer.find.outcome).toHaveText("Not found");
  await viewer.expectMarked({ current: [], found: [] });
  // The first Escape closes the row, the second one the viewer.
  await viewer.find.field.press("Escape");
  await expect(viewer.find.row).toBeHidden();
  await viewer.press("Escape");
  await app.viewers.expectClosed(FILE);
});

test("Find says that a document has no text, as a scan", async ({ page }) => {
  const { viewer } = await view(page, [{ lines: [] }, { lines: [] }]);
  await viewer.button("Find").click();
  await viewer.find.field.fill("meadow");
  await expect(viewer.find.outcome).toHaveText("This document has no text to search");
});

test("Find searches the other pages when one is damaged, and says so", async ({ page }) => {
  const { viewer } = await view(page, [
    { lines: ["The first lantern"] },
    { lines: ["The last lantern"] },
    { lines: [], isDamaged: true },
  ]);
  await viewer.button("Find").click();
  const { field, outcome } = viewer.find;
  await field.fill("lantern");
  await expect(outcome).toHaveText("1 of 2, 1 page could not be read");
  // Back over the damaged page.
  await field.press("Shift+Enter");
  await expect(outcome).toHaveText("2 of 2, 1 page could not be read");
  await viewer.expectMarked({ current: ["lantern"], found: [] });
  await field.fill("elephant");
  await expect(outcome).toHaveText("Not found, 1 page could not be read");
});

test("Find shows a match at the left edge of a page that is wider than the view", async ({ page }) => {
  const { viewer } = await view(page, [{ lines: ["lantern"], width: 1600, height: 700 }]);
  for (let step = 0; step < 6; step += 1) await viewer.button("Zoom in").click();
  await viewer.expectDrawn(1);
  await viewer.button("Find").click();
  await viewer.find.field.fill("lantern");
  await expect(viewer.find.outcome).toHaveText("1 of 1");
  await viewer.expectMarked({ current: ["lantern"], found: [] });
});

test("Find knows a word that is broken by a soft hyphen", async ({ page }) => {
  const { viewer } = await view(page, [{ lines: ["The har~", "bour"] }], {
    letters: { "~": "\u00ad" },
  });
  await viewer.button("Find").click();
  await viewer.find.field.fill("harbour");
  await expect(viewer.find.outcome).toHaveText("1 of 1");
  await viewer.expectMarked({ current: ["harbour"], found: [] });
});

test("going fast through the matches leaves no text on pages far away", async ({ page }) => {
  // So far apart that none is near the view while another is shown.
  const pages = Array.from({ length: 300 }, (_, index) => ({
    lines: [`Sheet ${String(index + 1)}`, index % 10 === 0 ? "lantern" : "Meadow"],
  }));
  const { viewer } = await view(page, pages);
  await viewer.button("Find").click();
  await viewer.find.field.fill("lantern");
  await expect(viewer.find.outcome).toHaveText("1 of 30");
  await viewer.hurryOn(25);
  await expect(viewer.find.outcome).toHaveText("26 of 30");
  await viewer.expectDrawn(251);
  await viewer.expectMarked({ current: ["lantern"], found: [] });
  await expect.poll(() => viewer.texts("lantern")).toEqual(["251: 1"]);
});

test("more matches than a call takes arguments are marked, and no text is there twice", async ({ page }) => {
  const line = "e".repeat(170);
  const lines = ["Meadow", ...Array.from({ length: 108 }, () => line)];
  const { viewer } = await view(
    page,
    Array.from({ length: 12 }, () => ({ lines })),
    {
      fontSize: 4,
      leading: 4.5,
    },
  );
  for (let step = 0; step < 7; step += 1) await viewer.button("Zoom out").click();
  await viewer.expectDrawn(4);
  await viewer.button("Find").click();
  await viewer.find.field.fill("e");
  await expect(viewer.find.outcome).toHaveText(/ of 220,332$/, { timeout: 15_000 });
  await viewer.button("Zoom in").click();
  await viewer.expectDrawn(1);
  await viewer.expectDrawn(4);
  expect((await viewer.texts("Meadow")).slice(0, 4)).toEqual(["1: 1", "2: 1", "3: 1", "4: 1"]);
});

test("Retry during a search goes on with it, and the page is said again", async ({ page }) => {
  writePdf("pdf", FILE, [
    { lines: ["Meadow"] },
    { lines: ["Bridge"], padding: 200_000 },
    { lines: ["Harbour"] },
  ]);
  const app = new FdashApp(page);
  await app.open();
  await app.left.goTo("/work/pdf");
  // A part within the second page, which opening the document does not need.
  const content = await app.traffic.dropContentReads(140_000);
  await app.left.cursorTo(FILE);
  await app.left.list.press("F3");
  const viewer = new PdfViewerPage(page, FILE);
  await viewer.expectDrawn(1);
  await viewer.button("Find").click();
  await viewer.find.field.fill("meadow");
  await expect(viewer.note).toHaveText("This document could not be read: fdash did not answer.");
  await expect(viewer.find.outcome).not.toHaveText("1 of 1");
  await content.restore();
  await viewer.button("Retry").click();
  await expect(viewer.find.outcome).toHaveText("1 of 1");
  await expect(viewer.position).toHaveText("Page 1 of 3");
  await expect(viewer.note).toBeHidden();
});
