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

async function view(page: Page, pages = REPORT) {
  writePdf("pdf", FILE, pages);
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
