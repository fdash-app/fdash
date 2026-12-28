import { writeFactsFiles } from "./fixtures/facts-files.ts";
import { expect, test } from "./fixtures/test.ts";
import { AccessibilityScan } from "./pages/accessibility-scan.ts";
import { DescribedScreen } from "./pages/described-screen.ts";
import { FdashApp } from "./pages/fdash-app.ts";

/** A viewer whose plugin describes a screen, on a phone: a tap opens it, its buttons step, Back closes it. */
test("a tap opens it, a button goes to the next file, and Back closes it", async ({ page }, info) => {
  writeFactsFiles();
  const app = new FdashApp(page);
  await app.openSingle();
  await app.single.goTo("/work/facts");
  await app.single.tapRow("a.facts");
  const first = new DescribedScreen(page, "a.facts");
  await first.expectText("a.facts, 5 bytes");
  await first.expectText("File 1 of 3");
  await new AccessibilityScan(page, info).expectNoViolations("the screen of a viewer on a phone");
  await first.button("Next").tap();
  const next = new DescribedScreen(page, "b.facts");
  await next.expectText("It begins with: The second");
  await next.expectText("File 2 of 3");
  await page.goBack();
  await expect(next.root).toBeHidden();
  await app.single.expectCursor("b.facts");
});
