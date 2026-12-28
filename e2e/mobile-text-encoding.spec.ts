import { expect, test } from "./fixtures/test.ts";
import { writeText, writeViewerFiles } from "./fixtures/work-root.ts";
import { AccessibilityScan } from "./pages/accessibility-scan.ts";
import { FdashApp } from "./pages/fdash-app.ts";
import { expectForFinger, expectHeaderForFinger } from "./pages/finger-targets.ts";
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
  await app.viewers.expectSaid(FILE, "Windows-1250 (guessed)");

  for (const width of [320, 390, 412]) {
    await app.resizeTo(width);
    await expectHeaderForFinger(app.viewers.viewer(FILE), ["Find", "Go to", "More"], width);
    await app.expectNoPageOverflow();
  }
  // The row below it takes its own presses.
  await text.button("Find").tap();
  await expect(text.panel("Find").field).toBeFocused();
  await expectHeaderForFinger(app.viewers.viewer(FILE), ["Find", "Go to"], 412);
  await text.button("Find").tap();
  await expect(text.panel("Find").row).toBeHidden();
  for (const one of await (await text.openEncodings()).all()) await expectForFinger(one, 412);
  await new AccessibilityScan(page, info).expectNoViolations("the encodings of a text");
  await text.pickEncoding("ISO-8859-2");
  await text.chooseEncoding("Windows-1252");
  await expect(text.text).toContainText("Pøíliš");
  await text.chooseEncoding("Automatic");
  await expect(text.text).toContainText("Příliš žluťoučký kůň");
});
