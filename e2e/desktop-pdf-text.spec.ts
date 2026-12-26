import type { Page } from "@playwright/test";
import { type PdfPage, writePdf } from "./fixtures/pdf-files.ts";
import { expect, test } from "./fixtures/test.ts";
import { AccessibilityScan } from "./pages/accessibility-scan.ts";
import { FdashApp } from "./pages/fdash-app.ts";
import { PdfText } from "./pages/pdf-text.ts";
import { PdfViewerPage } from "./pages/pdf-viewer.ts";

/** The text over the pages of a PDF: it lies on its picture, is selected and copied. */
const FILE = "text.pdf";

/** Pages that differ in their number only. */
const sheets = (count: number): PdfPage[] =>
  Array.from({ length: count }, (_, index) => ({ lines: [`Sheet ${String(index + 1)}`, "Meadow"] }));

const REPORT: readonly PdfPage[] = [
  {
    lines: ["Meadow", "The copper lantern hangs", "over the wooden bridge", "since last winter"],
    height: 260,
  },
  { lines: ["Harbour", "A second page goes on", "where the first one ends"], height: 260 },
  { lines: ["Garden", "The last page"], height: 260 },
];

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

test("the text lies over its picture at every zoom, on turned pages too", async ({ page }) => {
  const { viewer, text } = await view(page, [
    ...REPORT.slice(0, 1),
    { lines: ["Turned"], rotate: 180, height: 260 },
  ]);
  await text.expectOverItsPicture(1, "Meadow");
  await text.expectOverItsPicture(2, "Turned");
  for (const button of ["Zoom in", "Zoom in", "Zoom out", "Zoom out", "Zoom out", "Fit to width"] as const) {
    await viewer.button(button).click();
    await text.expectOverItsPicture(1, "Meadow");
  }
  await page.setViewportSize({ width: 900, height: 600 });
  await text.expectOverItsPicture(1, "Meadow");
});

test("a drag over lines selects word after word, and copies them as text only", async ({ page }) => {
  const { viewer, text } = await view(page);
  const from = await text.edgeOf(1, "lantern", "left");
  const seen = await text.drag(from, await text.edgeOf(1, "wooden", "right"));
  // Between the lines it never takes in more than the line it left.
  const lengths = seen.map((selected) => selected.length);
  expect(Math.max(...lengths)).toBeLessThanOrEqual("lantern hangs\nover the wooden bridge".length);
  expect(seen.at(-1)).toBe("lantern hangs\nover the wooden");
  expect(await text.copied()).toEqual({ "text/plain": "lantern hangs\nover the wooden" });

  await viewer.button("Zoom in").click();
  await viewer.expectDrawn(1);
  expect(await text.selected()).toBe("lantern hangs\nover the wooden");
});

test("a drag goes over the end of a page, and may start beside the text", async ({ page }) => {
  const { viewer, text } = await view(page);
  await viewer.button("Zoom out").click();
  await viewer.expectDrawn(2);
  const from = await text.edgeOf(1, "since", "left");
  const seen = await text.drag({ x: from.x - 15, y: from.y }, await text.edgeOf(2, "second", "right"));
  const all = "since last winter\nHarbour\nA second";
  expect(seen.at(-1)?.replaceAll(/\n+/g, "\n")).toBe(all);
  for (const selected of seen) expect(selected.trim().length).toBeLessThanOrEqual(all.length + 3);

  // A press beside the text lets it go.
  await text.clickPaper(1);
  expect(await text.selected()).toBe("");
});

test("Select all reads the pages that were not seen, without the header", async ({ page }) => {
  const pages = sheets(30);
  const { viewer, text } = await view(page, pages);
  await viewer.press("Control+a");
  await expect
    .poll(async () => (await text.selected()).trim().split(/\s*\n\s*/))
    .toEqual(pages.flatMap(({ lines }) => lines));
  await expect(viewer.note).toBeHidden();
});

test("Select all of a long document says how much of it is selected", async ({ page }) => {
  const { viewer, text } = await view(page, sheets(130));
  await viewer.press("Control+a");
  await expect(viewer.note).toHaveText("Selected: the text of 100 of 130 pages.");
  // It is said for as long as that is selected.
  await text.clickPaper(1);
  await expect(viewer.note).toBeHidden();
});

test("pages far away are let go and drawn again, and keep a selection", async ({ page }) => {
  const { viewer, text } = await view(page, sheets(30));
  await text.drag(await text.edgeOf(1, "Sheet", "left"), await text.edgeOf(1, "Sheet", "right"));
  await viewer.press("End");
  await viewer.expectDrawn(30);
  await expect(viewer.picture(1)).toHaveCount(0);
  await expect(viewer.pdfPage(1)).toHaveAttribute("aria-busy", "true");
  expect(await text.selected()).toBe("Sheet");
  await viewer.press("Home");
  await viewer.expectDrawn(1);
  await text.expectOverItsPicture(1, "Meadow");
});

test("a screen reader gets the text of a page once, and of a scan that it is a picture", async ({
  page,
}, info) => {
  const { viewer } = await view(page, [...REPORT.slice(0, 1), { lines: [], height: 260 }]);
  await viewer.expectDrawn(2);
  await expect(viewer.pdfPage(1)).toMatchAriaSnapshot(`
    - group "Page 1":
      - text: Meadow The copper lantern hangs over the wooden bridge since last winter
  `);
  await expect(viewer.pdfPage(2)).toMatchAriaSnapshot(`
    - group "Page 2":
      - img "Picture without text"
  `);
  await new AccessibilityScan(page, info).expectNoViolations("PDF viewer");
});
