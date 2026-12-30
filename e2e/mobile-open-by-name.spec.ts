import { writeProbeFiles } from "./fixtures/media-files.ts";
import { expect, test } from "./fixtures/test.ts";
import { writeText, writeViewerFiles } from "./fixtures/work-root.ts";
import { FdashApp } from "./pages/fdash-app.ts";

/** A tap on a phone: the text waits for one round trip, whatever was opened before (see `desktop-open-by-name.spec.ts`). */
test("a text waits for one answer, and no list is asked for again", async ({ page }) => {
  const app = new FdashApp(page);
  writeViewerFiles();
  writeText("second.txt", "The second\n");
  await app.openSingle();
  await app.single.goTo("/work/texts");
  await app.single.expectFolder("texts");
  await app.single.tapRow("hello.txt");
  await expect(app.viewers.textOf("hello.txt")).toContainText("Hello from fdash");
  await app.viewers.close("hello.txt");
  await app.single.expectFolder("texts");

  const others = await Promise.all(["/plugins", "/roots"].map((path) => app.traffic.countRequests(path)));
  const probe = await app.traffic.holdRequests("/fs/hints");
  const reads = await app.traffic.holdContentReads();
  await app.single.tapRow("second.txt");
  await probe.expectHeld();
  await reads.expectHeld();
  await expect(app.viewers.shownFrameElement).toBeHidden();
  await probe.release();
  await reads.release();
  await expect(app.viewers.textOf("second.txt")).toHaveText("The second\n");
  expect(others.map(({ count }) => count())).toEqual([0, 0]);
});

test("a picture named as a text opens as a picture, and Back leaves it", async ({ page }) => {
  const app = new FdashApp(page);
  writeProbeFiles();
  await app.openSingle();
  await app.single.goTo("/work/probe");
  await app.single.expectFolder("probe");
  await app.single.tapRow("photo.txt");
  await app.viewers.expectOpen("photo.txt", "Image viewer");
  await page.goBack();
  await app.viewers.expectClosed("photo.txt");
  await app.single.expectFolder("probe");
});

test("a file named as a text that no viewer opens asks, over the folder it is in", async ({ page }) => {
  const app = new FdashApp(page);
  writeViewerFiles();
  await app.openSingle();
  await app.single.goTo("/work/texts");
  await app.single.expectFolder("texts");
  const probe = await app.traffic.answerProbe("video");
  await app.single.tapRow("hello.txt");
  await app.viewers.expectChoices("hello.txt", ["Text editor", "Download"]);
  await probe.restore();
  await app.viewers.expectClosed("hello.txt");
});
