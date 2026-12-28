import { writeProbeFiles } from "./fixtures/media-files.ts";
import { pdf } from "./fixtures/pdf-files.ts";
import { expect, test } from "./fixtures/test.ts";
import { removeText, writeText, writeViewerFiles } from "./fixtures/work-root.ts";
import { FdashApp } from "./pages/fdash-app.ts";

/**
 * A file opens in the viewer its name tells while its content is asked for (ADR-0034): the viewer reads the file
 * meanwhile, and nothing of it is seen before it is known that the viewer is the right one.
 */
const HELLO = "Hello from fdash\nčeština, 日本語\n";

test("a text is read while its type is asked for, and nothing else is waited for", async ({ page }) => {
  const app = new FdashApp(page);
  writeViewerFiles();
  await app.open();
  await app.left.goTo("/work/texts");
  await app.left.expectFolder("texts");
  const probe = await app.traffic.holdRequests("/fs/hints");
  const reads = await app.traffic.holdContentReads();
  await app.left.cursorTo("hello.txt");
  await app.left.list.press("F3");
  // Both are on their way at once: one round trip.
  await probe.expectHeld();
  await reads.expectHeld();
  await expect(app.viewers.viewer("hello.txt")).toBeVisible();
  await reads.release();
  await expect(app.viewers.shownFrameElement).toBeHidden();
  await probe.release();
  await expect(app.viewers.textOf("hello.txt")).toHaveText(HELLO);
  await app.viewers.expectPageFocused("hello.txt", "Text viewer");
});

test("a picture named as a text is never shown as one", async ({ page }) => {
  const app = new FdashApp(page);
  writeProbeFiles();
  await app.open();
  await app.left.goTo("/work/probe");
  await app.left.expectFolder("probe");
  const probe = await app.traffic.holdRequests("/fs/hints");
  await app.left.cursorTo("photo.txt");
  await app.left.list.press("F3");
  await probe.expectHeld();
  await expect(app.viewers.viewer("photo.txt")).toBeVisible();
  await expect(app.viewers.shownFrameElement).toBeHidden();
  await probe.release();
  await app.viewers.expectOpen("photo.txt", "Image viewer");
  await app.viewers.close("photo.txt");
  await app.left.expectFolder("probe");
});

test("the page of a picture loads out of sight, and gives way when the file is no picture", async ({
  page,
}) => {
  const app = new FdashApp(page);
  writeViewerFiles();
  writeText("letter.png", pdf([{ lines: ["It is a letter"] }]).toString("latin1"));
  await app.open();
  await app.left.goTo("/work/texts");
  await app.left.expectFolder("texts");
  const probe = await app.traffic.holdRequests("/fs/hints");
  await app.left.cursorTo("letter.png");
  await app.left.list.press("F3");
  await probe.expectHeld();
  await app.viewers.expectLoadedUnseen("letter.png", "Image viewer");
  await probe.release();
  await app.viewers.expectOpen("letter.png", "PDF viewer");
  await app.viewers.expectPageFocused("letter.png", "PDF viewer");
});

test("a file that went away says so in the viewer of its name", async ({ page }) => {
  const app = new FdashApp(page);
  writeViewerFiles();
  await app.open();
  await app.left.goTo("/work/texts");
  await app.left.expectFolder("texts");
  await app.left.cursorTo("hello.txt");
  removeText("hello.txt");
  await app.left.list.press("F3");
  await expect(app.viewers.noteOf("hello.txt")).toContainText("could not be read");
  await expect(app.viewers.retryOf("hello.txt")).toBeVisible();
});
