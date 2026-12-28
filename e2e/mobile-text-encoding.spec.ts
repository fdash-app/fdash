import { expect, test } from "./fixtures/test.ts";
import { writeText, writeViewerFiles } from "./fixtures/work-root.ts";
import { AccessibilityScan } from "./pages/accessibility-scan.ts";
import { FdashApp } from "./pages/fdash-app.ts";
import { LargeText } from "./pages/large-text.ts";

const FILE = "czech.txt";

test("the encoding of a text is chosen by finger, on a narrow phone too", async ({ page }, info) => {
  writeViewerFiles();
  // "Příliš žluťoučký kůň" in Windows-1250.
  writeText(FILE, Buffer.from("50f8ed6c699a209e6c759d6f75e86bfd206bf9f20a", "hex"));
  const app = new FdashApp(page);
  await app.open();
  await app.single.goTo("/work/texts");
  await app.single.tapRow(FILE);
  await app.viewers.expectOpen(FILE, "Text viewer");
  const text = new LargeText(page, FILE);
  await expect(text.text).toContainText("Příliš žluťoučký kůň");
  await text.expectEncoding("Automatic (Windows-1250)");
  await new AccessibilityScan(page, info).expectNoViolations("a text with the choice of its encoding");

  for (const width of [320, 412]) {
    await app.resizeTo(width);
    await text.expectEncodingForFinger(width);
    await app.expectNoPageOverflow();
  }
  await text.encoding.selectOption("ISO-8859-2");
  await expect(text.encoding).toHaveValue("iso-8859-2");
  await text.encoding.selectOption("Windows-1252");
  await expect(text.text).toContainText("Pøíliš");
  await text.encoding.selectOption("Automatic");
  await expect(text.text).toContainText("Příliš žluťoučký kůň");
});
