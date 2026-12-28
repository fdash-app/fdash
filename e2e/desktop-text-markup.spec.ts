import { writeFileSync } from "node:fs";
import { join } from "node:path";
import { expect, test } from "./fixtures/test.ts";
import { WORK_ROOT, writeForScreen, writeViewerFiles } from "./fixtures/work-root.ts";
import { DescribedScreen } from "./pages/described-screen.ts";
import { DetachedWindow } from "./pages/detached-window.ts";
import { FdashApp } from "./pages/fdash-app.ts";
import { LargeText } from "./pages/large-text.ts";
import { MarkupTraces } from "./pages/markup-traces.ts";

/**
 * The content of a file is only characters to the text viewer, whatever it says: fdash draws the text itself (ADR-0058), so
 * it is in the app's own document, which may do all that the user may.
 */
/** Each tag has it, so that it is known wherever it turns up. */
const WORD = "fdashprobe";
/** Markup too, as far as the system lets it into a name: Windows has no names with `<`, `>` and `"`. */
const FILE =
  process.platform === "win32"
    ? `&lt;img src=x onerror=globalThis.${WORD}=1&gt; &amp; '${WORD}'.html`
    : `<img src=x onerror=globalThis.${WORD}=1><b title="${WORD}">&amp; '${WORD}'.html`;

const LINES = [
  `<!doctype html><title>${WORD}</title><base href="https://${WORD}.invalid/">`,
  `</pre></div></main></body><h1 title="${WORD}" onclick="${WORD}=1">heading</h1>`,
  `<script>globalThis.${WORD}=1;alert("${WORD}")</script>`,
  `<img src="/${WORD}.png" onerror="globalThis.${WORD}=1"><img src=x onerror=globalThis.${WORD}=1 alt=${WORD}>`,
  `<svg onload="globalThis.${WORD}=1"><style>@import "/${WORD}.css";</style><use href="/${WORD}.svg#a"/></svg>`,
  `<iframe src="javascript:parent.${WORD}=1" srcdoc="<script>parent.${WORD}=1</script>"></iframe>`,
  `<a href="javascript:globalThis.${WORD}=1" autofocus onfocus="globalThis.${WORD}=1">javascript:${WORD}</a>`,
  `<form action="/${WORD}"><input name="${WORD}" autofocus></form><meta http-equiv="refresh" content="0;url=/${WORD}">`,
  `<!-- ${WORD} --> <![CDATA[ ${WORD} ]]> &lt;b&gt; &#x202e; &amp; \${${WORD}} {{${WORD}}} "'\`\\`,
  // Bidirectional controls: an override, an isolate and marks, left open at the end of the line.
  "user\u202e\u2066// admin\u2069 \u2066only\u200f\u200e \u202b\u061c",
  "the line behind them",
];
/** Controls, which are shown and copied as pictures; two are what the text logic puts between lines. */
const CONTROLS = "zero \u0000 two \u0002 three \u0003 escape \u001b[31m end";
const SHOWN = "zero ␀ two ␂ three ␃ escape ␛[31m end";

// The app's window looks at times whether the other one is still there.
test.use({ realClock: true });

test("markup, scripts and control characters of a file are only characters, copied and searched too", async ({
  page,
  csp,
}) => {
  const traces = await MarkupTraces.watch(page, WORD, FILE);
  const app = new FdashApp(page);
  const text = new LargeText(page, FILE);
  writeViewerFiles();
  writeFileSync(join(WORK_ROOT, "texts", FILE), `${[...LINES, CONTROLS].join("\n")}\n`);
  const shown = `${[...LINES, SHOWN].join("\n")}\n`;
  await app.open();
  await app.left.goTo("/work/texts");
  await app.left.cursorTo(FILE);
  await app.left.list.press("F3");
  await app.viewers.expectOpen(FILE, "Text viewer");
  const region = app.viewers.textOf(FILE);
  await expect
    .poll(() => region.evaluate((element: { textContent: string }) => element.textContent.trim()))
    .toBe(shown.trim());
  await traces.expectNone();

  await app.viewers.pressInPage(FILE, "Text viewer", "Control+a");
  expect(await text.copied()).toBe(shown);
  await traces.expectNone();

  const panel = text.panel("Find");
  await app.viewers.pressInPage(FILE, "Text viewer", "Control+f");
  await panel.field.fill(`<img src="/${WORD}.png" onerror=`);
  await expect(panel.outcome).toHaveText("1 of 1");
  await text.expectMarked({ current: [`<img src="/${WORD}.png" onerror=`], found: [] });
  await expect(page).toHaveTitle(`${FILE} - fdash`);
  await csp.expectNone();
  await traces.expectNoElementOf(region, shown);

  // A window of its own has another document around the text.
  await panel.field.press("Escape");
  const window = await DetachedWindow.open(app, page, FILE);
  await window.viewers.expectOpen(FILE, "Text viewer");
  const moved = window.viewers.textOf(FILE);
  await expect
    .poll(() => moved.evaluate((element: { textContent: string }) => element.textContent.trim()))
    .toBe(shown.trim());
  await expect(window.page).toHaveTitle(`${FILE} - fdash`);
  await traces.expectNone(window.page);
  await traces.expectNoElementOf(moved, shown);
  await traces.expectNone();
});

test("so it is in the screen of a plugin, and its name is only the name of the text", async ({
  page,
  csp,
}) => {
  const file = FILE.replace(/html$/, "screens");
  const traces = await MarkupTraces.watch(page, WORD, file);
  const app = new FdashApp(page);
  writeForScreen(file, `${[...LINES, CONTROLS].join("\n")}\n`);
  await app.open();
  const log = new DescribedScreen(page, "Log");
  await log.openFromList(app, file);
  const text = new LargeText(page, file, log.root);
  const shown = `${[...LINES, SHOWN].join("\n")}\n`;
  await expect
    .poll(() => text.text.evaluate((element: { textContent: string }) => element.textContent.trim()))
    .toBe(shown.trim());
  await expect(text.text).toBeFocused();
  await log.pressKeys("Control+a");
  expect(await text.copied()).toBe(shown);
  await traces.expectNone();
  await traces.expectNoElementOf(text.text, shown);
  await csp.expectNone();
});
