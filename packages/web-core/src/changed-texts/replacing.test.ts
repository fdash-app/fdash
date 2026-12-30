import { CHANGED_TEXT_MAX_BYTES } from "@fdash-app/contracts";
import { describe, expect, it } from "vitest";
import { FILE, openedPage, Page, settle } from "./editing-bench.ts";

/** A page that looks for `text` and has `replacement` for it, with the first match selected. */
async function searching(file: string, text: string, replacement: string) {
  const opened = await openedPage(file);
  opened.page.text.search({ text, replacement });
  opened.page.text.act({ do: "findNext" });
  return opened;
}

const newsOf = (page: Page) => page.text.view().news;

describe("replacing", () => {
  it("changes the marked match and goes to the next one, from the end back to the first", async () => {
    const { page } = await searching("one two one two", "two", "2");
    page.text.selected({ from: 8, to: 8 });
    page.text.act({ do: "findNext" });
    expect(page.text.selection).toEqual({ from: 12, to: 15 });
    page.text.act({ do: "replace" });
    expect(page.stage.shown).toBe("one two one 2");
    expect(page.text.view().found?.current).toEqual({ from: 4, to: 7 });
    expect(page.text.isUnsaved).toBe(true);
  });

  it("only goes to the next match while none is selected", async () => {
    const { page } = await searching("one one", "one", "1");
    page.text.selected({ from: 1, to: 1 });
    page.text.act({ do: "replace" });
    expect([page.text.text, page.text.selection]).toEqual(["one one", { from: 4, to: 7 }]);
    expect(page.text.isUnsaved).toBe(false);
  });

  it("goes behind what came, also when that has what is searched", async () => {
    const { page } = await searching("a-a", "a", "xax");
    page.text.act({ do: "replace" });
    expect([page.text.text, page.text.selection]).toEqual(["xax-a", { from: 4, to: 5 }]);
    page.text.act({ do: "replaceAll" });
    expect(page.text.text).toBe("xxaxx-xax");
    expect(newsOf(page)).toMatchObject({ replaced: 2 });
  });

  it("replaces all matches, which do not overlap, says how many and is taken back at once", async () => {
    const { core, later, page } = await searching("aaaaa bb aa", "aa", "");
    page.text.selected({ from: 7, to: 7 });
    page.text.act({ do: "replaceAll" });
    expect(page.text.text).toBe("a bb ");
    // The cursor stays among the same letters.
    expect(page.text.selection).toEqual({ from: 3, to: 3 });
    expect(newsOf(page)).toMatchObject({ replaced: 3, canUndo: true, isChanged: true });
    await later.pass(1_000);
    expect(core.textOf(FILE)).toBe("a bb ");
    page.text.turn("undo");
    expect(page.text.text).toBe("aaaaa bb aa");
    expect(newsOf(page)).not.toHaveProperty("replaced");
  });

  it("holds the case of letters as the search does", async () => {
    const { page } = await openedPage("Aa aa 🎉🎉");
    page.text.search({ text: "aa", matchCase: true, replacement: "b" });
    page.text.act({ do: "replaceAll" });
    expect(page.text.text).toBe("Aa b 🎉🎉");
    page.text.search({ text: "🎉", replacement: "🎈🎈" });
    page.text.act({ do: "replaceAll" });
    expect(page.text.text).toBe("Aa b 🎈🎈🎈🎈");
    expect(newsOf(page)).toMatchObject({ replaced: 2 });
  });

  it("writes line ends as the text has them, and half a letter as no letter", async () => {
    const { page } = await searching("a.b", ".", "\r\n\uD800");
    page.text.act({ do: "replace" });
    expect(page.text.text).toBe("a\n\uFFFDb");
  });

  it("does nothing without a replacement or without something to look for", async () => {
    const { page } = await openedPage("one");
    page.text.search({ text: "one" });
    page.text.act({ do: "replaceAll" });
    page.text.search({ text: "", replacement: "x" });
    page.text.act({ do: "replaceAll" });
    expect([page.text.text, page.text.isUnsaved]).toEqual(["one", false]);
    expect(newsOf(page)).not.toHaveProperty("replaced");
  });

  it("says that nothing was there to replace", async () => {
    const { page } = await openedPage("one");
    page.text.search({ text: "two", replacement: "x" });
    page.text.act({ do: "replaceAll" });
    expect(newsOf(page)).toMatchObject({ replaced: 0 });
    expect(page.text.isUnsaved).toBe(false);
  });

  it("waits for the letters that are composed", async () => {
    const { page } = await searching("one", "one", "1");
    page.stage.isComposing = true;
    page.text.act({ do: "replace" });
    expect(page.text.text).toBe("one");
    page.stage.composed();
    expect(page.text.text).toBe("1");
  });

  it("does nothing in a text that another view edits", async () => {
    const { core, later, page } = await openedPage("one one");
    page.type("!");
    await settle();
    const other = new Page(core, later, { view: "view2" });
    await settle();
    expect(other.state).toBe("watching");
    other.text.search({ text: "one", replacement: "1" });
    other.text.act({ do: "findNext" });
    other.text.act({ do: "replace" });
    other.text.act({ do: "replaceAll" });
    expect([other.text.text, other.text.isUnsaved]).toEqual(["one one!", false]);
    page.text.search({ text: "one", replacement: "1" });
    page.text.act({ do: "replaceAll" });
    await later.pass(1_000);
    expect(core.textOf(FILE)).toBe("1 1!");
  });

  it("does nothing while the text is given up", async () => {
    const { later, page } = await searching("one", "one", "1");
    page.type("!");
    const discarded = page.text.discard();
    page.text.act({ do: "replaceAll" });
    expect(page.text.text).toBe("one!");
    await later.pass(1_000);
    expect(await discarded).toBe(true);
    expect(page.text.text).toBe("one");
  });

  it("changes nothing when the text would grow past what can be kept, and says so", async () => {
    const { page } = await searching("a".repeat(2_000), "a", "x".repeat(1_000));
    page.text.act({ do: "replaceAll" });
    expect([page.text.text.length, page.text.isUnsaved, page.notice]).toEqual([2_000, false, "notReplaced"]);
    expect(newsOf(page)).not.toHaveProperty("replaced");
    page.text.act({ do: "findNext" });
    expect(page.notice).toBeUndefined();
    // What is larger than what can be opened and not than what can be kept is replaced.
    page.text.search({ text: "a", replacement: "x".repeat(200) });
    page.text.act({ do: "replaceAll" });
    expect(page.text.text.length).toBe(400_000);
    expect(page.text.text.length).toBeLessThan(CHANGED_TEXT_MAX_BYTES);
  });

  it("says that the encoding lacks a letter of the replacement", async () => {
    const { core, later, page } = await openedPage("a x\n", { encoding: "windows-1250" });
    page.text.search({ text: "x", replacement: "č" });
    page.text.act({ do: "replaceAll" });
    expect(page.text.text).toBe("a č\n");
    expect(page.notice).toBe("lacking");
    expect(await page.text.save(true)).toBe(false);
    page.text.answer("toUtf8");
    await later.pass(1_000);
    expect(core.textOf(FILE)).toBe("a č\n");
  });
});
