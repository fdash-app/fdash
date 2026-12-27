import { writePdf } from "./fixtures/pdf-files.ts";
import { expect, test } from "./fixtures/test.ts";
import { FdashApp } from "./pages/fdash-app.ts";
import { PdfText } from "./pages/pdf-text.ts";
import { PdfViewerPage } from "./pages/pdf-viewer.ts";
import { Touch } from "./pages/touch.ts";

const FILE = "text.pdf";

test("on a phone the text lies over its picture, and a finger on it scrolls", async ({ page }) => {
  const pages = Array.from({ length: 8 }, (_, index) => ({
    lines: [`Sheet ${String(index + 1)}`, "Meadow"],
  }));
  writePdf("pdf", FILE, pages);
  const app = new FdashApp(page);
  await app.open();
  await app.single.goTo("/work/pdf");
  await app.single.tapRow(FILE);
  await app.viewers.expectOpen(FILE, "PDF viewer");
  const viewer = new PdfViewerPage(page, FILE);
  const text = new PdfText(page, viewer);
  await text.expectOverItsPicture(1, "Meadow");

  await viewer.button("Next page").tap();
  await expect(viewer.position).toHaveText("Page 2 of 8");
  const from = await text.edgeOf(2, "Sheet", "right");
  const { height } = (await viewer.pdfPage(2).boundingBox()) ?? { height: 0 };
  const touch = new Touch(page);
  // Down by most of a page, from the text itself.
  await touch.swipe(from, { x: from.x, y: from.y + height * 0.8 });
  await expect(viewer.position).toHaveText("Page 1 of 8");
  expect(await text.selected()).toBe("");
  await viewer.button("Zoom in").tap();
  await text.expectOverItsPicture(1, "Meadow");
});
