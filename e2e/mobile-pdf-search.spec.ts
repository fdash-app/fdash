import { writePdf } from "./fixtures/pdf-files.ts";
import { expect, test } from "./fixtures/test.ts";
import { FdashApp } from "./pages/fdash-app.ts";
import { PdfViewerPage } from "./pages/pdf-viewer.ts";

const FILE = "search.pdf";

test("on a phone Find goes to a match on a page that was not seen yet", async ({ page }) => {
  const pages = Array.from({ length: 20 }, (_, index) => ({
    lines: [`Sheet ${String(index + 1)}`, index === 14 ? "The lantern" : "Meadow"],
  }));
  writePdf("pdf", FILE, pages);
  const app = new FdashApp(page);
  await app.open();
  await app.single.goTo("/work/pdf");
  await app.single.tapRow(FILE);
  await app.viewers.expectOpen(FILE, "PDF viewer");
  const viewer = new PdfViewerPage(page, FILE);
  await viewer.expectDrawn(1);

  await viewer.button("Find").tap();
  const { row, field, outcome, button } = viewer.find;
  await field.fill("lantern");
  await expect(outcome).toHaveText("1 of 1");
  await expect(viewer.position).toHaveText("Page 15 of 20");
  await viewer.expectMarked({ current: ["lantern"], found: [] });
  await button("Close").tap();
  await expect(row).toBeHidden();
});

test("on a phone Find shows a match at the left edge of a page that is wider than the view", async ({
  page,
}) => {
  writePdf("pdf", FILE, [{ lines: ["lantern"] }]);
  const app = new FdashApp(page);
  await app.open();
  await app.single.goTo("/work/pdf");
  await app.single.tapRow(FILE);
  await app.viewers.expectOpen(FILE, "PDF viewer");
  const viewer = new PdfViewerPage(page, FILE);
  await viewer.expectDrawn(1);
  for (let step = 0; step < 5; step += 1) await viewer.button("Zoom in").tap();
  await viewer.expectDrawn(1);
  await viewer.button("Find").tap();
  await viewer.find.field.fill("lantern");
  await expect(viewer.find.outcome).toHaveText("1 of 1");
  await viewer.expectMarked({ current: ["lantern"], found: [] });
});
