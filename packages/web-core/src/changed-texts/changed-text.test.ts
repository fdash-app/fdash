import { describe, expect, it, vi } from "vitest";
import { fakeDigest, utf8 } from "../testing/fake-edit-logic.ts";
import { FILE, openedPage, Page, settle } from "./editing-bench.ts";

/** All that a user typed has to be in the file, kept by the core, or still in the page, which then asks before it goes. */
const isSafe = (page: Page, text: string) =>
  page.core.read(FILE) === text ||
  page.core.textOf(FILE) === text ||
  (page.text.text === text && (page.text.isAtRisk || page.text.isUnsent));

describe("a text that is edited", () => {
  it("is the file at first, and the core hears of it with the first letters only", async () => {
    const { core, page } = await openedPage("one\n");
    expect([page.state, page.text.text, page.text.isUnsaved]).toEqual(["editing", "one\n", false]);
    expect(core.kept.size).toBe(0);
  });

  it("begins where it was left", async () => {
    const { page } = await openedPage("one\ntwo\n", { byte: 4 });
    expect(page.text.selection).toEqual({ from: 4, to: 4 });
    expect(page.text.byte).toBe(4);
    expect(page.text.view().news).toMatchObject({ line: 2, column: 1 });
  });

  it("goes to the core with the first letter, and after it all letters of a second together", async () => {
    const { core, later, page } = await openedPage();
    page.type("a");
    expect(page.text.isAtRisk).toBe(true);
    await settle();
    expect([core.textOf(FILE), page.text.isAtRisk]).toEqual(["one\na", false]);
    expect(core.asked.filter((route) => route === "keep")).toHaveLength(1);
    page.type("b");
    await later.pass(500);
    page.type("c");
    await later.pass(499);
    expect(core.textOf(FILE)).toBe("one\na");
    await later.pass(1);
    expect(core.textOf(FILE)).toBe("one\nabc");
    expect(core.asked.filter((route) => route === "steps")).toHaveLength(1);
    expect(core.read(FILE)).toBe("one\n");
  });

  it("goes at once when it is much", async () => {
    const { core, page } = await openedPage();
    page.type("x".repeat(20_000));
    await settle();
    expect(core.textOf(FILE)).toHaveLength(20_004);
  });

  it("is saved, with what was typed a moment before", async () => {
    const { core, page } = await openedPage();
    page.type("a");
    const saved = page.text.save(true);
    await settle();
    expect(page.text.view().news).toMatchObject({ isChanged: true, isSaving: true });
    core.runSaves();
    expect(await saved).toBe(true);
    expect(core.read(FILE)).toBe("one\na");
    expect(core.kept.size).toBe(0);
    expect([page.text.isUnsaved, page.text.id]).toEqual([false, undefined]);
    expect(page.text.view().news).not.toHaveProperty("isSaving");
  });

  it("goes on after a save, with numbers that go on, and undo goes back over it", async () => {
    const { core, later, page } = await openedPage();
    page.type("a");
    void page.text.save(true);
    await settle();
    core.runSaves();
    await settle();
    page.text.turn("undo");
    expect(page.text.text).toBe("one\n");
    expect(page.stage.shown).toBe("one\n");
    await later.pass(1_000);
    expect(core.textOf(FILE)).toBe("one\n");
    const [kept] = core.kept.values();
    expect(kept?.file.original.step).toBe(1);
    expect(kept?.file.lastStep).toBe(2);
  });

  it("keeps what is typed during a save unsaved", async () => {
    const { core, later, page } = await openedPage();
    page.type("a");
    const saved = page.text.save(true);
    await settle();
    page.type("b");
    core.runSaves();
    expect(await saved).toBe(true);
    expect(core.read(FILE)).toBe("one\na");
    expect(page.text.isUnsaved).toBe(true);
    await later.pass(1_000);
    expect(core.textOf(FILE)).toBe("one\nab");
    void page.text.save(true);
    await settle();
    core.runSaves();
    expect(core.read(FILE)).toBe("one\nab");
  });

  it("knows a save whose event comes before its answer", async () => {
    const { core, page } = await openedPage();
    page.type("a");
    core.beforeAnswer = (route) => route === "save" && core.runSaves();
    expect(await page.text.save(true)).toBe(true);
    await settle();
    expect(core.read(FILE)).toBe("one\na");
    expect(page.text.view().news).not.toHaveProperty("isSaving");
    expect(page.text.isUnsaved).toBe(false);
  });

  it("shows the plan of a save where the plugin may not save by itself", async () => {
    const { core, page } = await openedPage();
    core.hasPreview = true;
    page.type("a");
    void page.text.save(false);
    await settle();
    expect(page.plans).toHaveLength(1);
    core.runSaves("cancelled");
    await settle();
    expect(page.text.view().notice).toEqual({ is: "notSaved", reason: "cancelled" });
    expect(page.text.isUnsaved).toBe(true);
  });

  it("says why it was not saved, and saves when it is asked again", async () => {
    const { core, page } = await openedPage();
    page.type("a");
    const saved = page.text.save(true);
    await settle();
    core.runSaves("noSpace");
    expect(await saved).toBe(false);
    expect(page.text.view()).toMatchObject({
      notice: { is: "notSaved", reason: "noSpace" },
      acts: ["save"],
    });
    page.text.answer("save");
    await settle();
    core.runSaves();
    await settle();
    expect([core.read(FILE), page.notice]).toEqual(["one\na", undefined]);
  });

  it("is the text of the file again when it is discarded", async () => {
    const { core, later, page } = await openedPage();
    page.type("a");
    await later.pass(1_000);
    expect(await page.text.discard()).toBe(true);
    await settle();
    expect([page.text.text, page.stage.shown, page.state]).toEqual(["one\n", "one\n", "editing"]);
    expect(core.kept.size).toBe(0);
  });

  it("changes nothing while letters are composed", async () => {
    const { page } = await openedPage();
    page.type("a");
    page.stage.isComposing = true;
    page.text.turn("undo");
    expect(page.text.text).toBe("one\na");
    page.type("b");
    page.stage.composed();
    expect(page.text.text).toBe("one\na");
  });

  it("does not take letters that its encoding lacks out of the text, and saves only once they have a place", async () => {
    const { core, page } = await openedPage("one\n", { encoding: "windows-1250" });
    page.type("č");
    expect(page.text.view()).toMatchObject({
      notice: { is: "lacking", letters: ["č"], encoding: "windows-1250" },
      acts: ["toUtf8"],
    });
    expect(page.text.isAtRisk).toBe(true);
    expect(await page.text.save(true)).toBe(false);
    expect(await page.text.keep()).toBe(false);
    page.text.answer("toUtf8");
    expect(page.notice).toBeUndefined();
    void page.text.save(true);
    await settle();
    core.runSaves();
    expect(core.read(FILE)).toBe("one\nč");
  });

  it("finds a text in what was typed", async () => {
    const { page } = await openedPage("one two one");
    page.text.search({ text: "one" });
    page.text.act({ do: "findNext" });
    expect(page.text.view().news).toMatchObject({ search: { state: "found", count: 2, number: 1 } });
    page.type(" ONE");
    page.text.act({ do: "findNext" });
    expect(page.stage.revealed).toEqual({ from: 0, to: 3 });
    page.text.act({ do: "findPrevious" });
    expect(page.text.selection).toEqual({ from: 12, to: 15 });
    expect(page.text.view().news).toMatchObject({ search: { count: 3, number: 3 } });
  });

  it("says what is found for as long as it is looked for, and which of it is selected", async () => {
    const { page } = await openedPage("one two one");
    const found = () => {
      const { places, current } = page.text.view().found ?? {};
      return [places?.map(({ from }) => from), current?.from];
    };
    const nothing = [undefined, undefined];
    page.text.search({ text: "one" });
    page.text.selected({ from: 0, to: 3 });
    expect(found()).toEqual(nothing);
    page.text.act({ do: "findNext" });
    expect(found()).toEqual([[0, 8], 8]);
    page.type(" one");
    expect(found()).toEqual([[0, 8, 12], undefined]);
    page.text.act({ do: "findPrevious" });
    expect(found()).toEqual([[0, 8, 12], 12]);
    const before = page.text.view().found;
    await settle();
    expect(page.text.view().found).toBe(before);
    page.text.turn("undo");
    expect(found()).toEqual([[0, 8], undefined]);
    page.text.search({ text: "none" });
    expect(found()).toEqual(nothing);
    page.text.search(undefined);
    expect(found()).toEqual(nothing);
  });

  it("goes to a line and answers where that is", async () => {
    const { page } = await openedPage("one\ntwo\nthree");
    expect(page.text.act({ do: "goToLine", line: 2 })).toEqual({ line: 2, lines: 3 });
    expect(page.stage.revealed).toEqual({ from: 4, to: 4 });
    expect(page.text.act({ do: "goToLine", line: 9 })).toEqual({ line: 3, lines: 3 });
  });
});

describe("the line to the core", () => {
  it("may break: what is typed goes there when it is back", async () => {
    const { core, later, page } = await openedPage();
    core.isAway = true;
    page.type("a");
    await later.pass(500);
    expect(page.notice).toBeUndefined();
    await later.pass(3_000);
    expect(page.notice).toBe("notKept");
    expect(page.text.isAtRisk).toBe(true);
    page.type("b");
    core.isAway = false;
    page.text.connected();
    await settle();
    expect([core.textOf(FILE), page.notice, page.text.isAtRisk]).toEqual(["one\nab", undefined, false]);
  });

  it("may lose the answer to the first steps: they are not kept twice", async () => {
    const { core, later, page } = await openedPage();
    core.lostAnswers = 1;
    page.type("a");
    await later.pass(1_000);
    page.type("b");
    await later.pass(10_000);
    expect(core.textOf(FILE)).toBe("one\nab");
    expect(core.kept.size).toBe(1);
    void page.text.save(true);
    await settle();
    core.runSaves();
    expect(core.read(FILE)).toBe("one\nab");
  });

  it("may lose the answer to later steps", async () => {
    const { core, later, page } = await openedPage();
    page.type("a");
    await later.pass(1_000);
    core.lostAnswers = 1;
    page.type("b");
    await later.pass(1_000);
    page.type("c");
    await later.pass(10_000);
    expect(core.textOf(FILE)).toBe("one\nabc");
  });

  it("may lose the answer to a save, whose event tells the end of it", async () => {
    const { core, later, page } = await openedPage();
    page.type("a");
    await later.pass(1_000);
    core.lostAnswers = 1;
    void page.text.save(true);
    await settle();
    core.runSaves();
    await later.pass(10_000);
    expect(core.read(FILE)).toBe("one\na");
    expect(page.text.isUnsaved).toBe(false);
    expect(page.text.view().news).not.toHaveProperty("isSaving");
    expect(page.notice).toBeUndefined();
  });

  it("may be away while a save ends", async () => {
    const { core, later, page } = await openedPage();
    page.type("a");
    void page.text.save(true);
    await settle();
    core.isAway = true;
    core.runSaves();
    page.type("b");
    await later.pass(5_000);
    core.isAway = false;
    page.text.connected();
    await later.pass(5_000);
    expect(core.read(FILE)).toBe("one\na");
    expect(core.textOf(FILE)).toBe("one\nab");
    expect(page.text.view().news).toMatchObject({ isChanged: true });
    expect(page.text.view().news).not.toHaveProperty("isSaving");
    expect(page.notice).toBeUndefined();
  });

  it("answers a save that has to wait at once, and saves it later", async () => {
    const { core, later, page } = await openedPage();
    page.type("a");
    core.isAway = true;
    expect(await page.text.save(true)).toBe(false);
    core.isAway = false;
    await later.pass(5_000);
    core.runSaves();
    await settle();
    expect(core.read(FILE)).toBe("one\na");
    expect(page.text.isUnsaved).toBe(false);
  });

  it("opens the file once the core is there", async () => {
    const { core, later } = await openedPage();
    core.isAway = true;
    const page = new Page(core, later);
    await later.pass(4_000);
    expect(page.text.view()).toMatchObject({ state: "opening", notice: { is: "notOpened" } });
    core.isAway = false;
    page.text.answer("retry");
    await settle();
    expect([page.state, page.text.text, page.notice]).toEqual(["editing", "one\n", undefined]);
  });
});

describe("the core", () => {
  it("may be killed during a save, which is offered again", async () => {
    const { core, page } = await openedPage();
    page.type("a");
    const saved = page.text.save(true);
    await settle();
    core.restart();
    page.text.connected();
    expect(await saved).toBe(false);
    await settle();
    expect(page.text.view().notice).toEqual({ is: "notSaved", reason: "interrupted" });
    expect(core.textOf(FILE)).toBe("one\na");
    page.text.answer("save");
    await settle();
    core.runSaves();
    expect(core.read(FILE)).toBe("one\na");
  });

  it("may have written the file and been killed before it could say so", async () => {
    const { core, page } = await openedPage();
    page.type("a");
    void page.text.save(true);
    await settle();
    core.restart();
    core.write(FILE, "one\na");
    page.text.connected();
    await settle();
    expect([page.text.isUnsaved, page.notice]).toEqual([false, undefined]);
    expect(page.text.view().news).not.toHaveProperty("isSaving");
  });

  it("may have lost all that it kept: it gets everything once more", async () => {
    const { core, later, page } = await openedPage();
    page.type("a");
    await later.pass(1_000);
    core.kept.clear();
    page.type("b");
    await later.pass(3_000);
    expect(core.textOf(FILE)).toBe("one\nab");
  });

  it("gets one step in the place of too many", async () => {
    const { core, later, page } = await openedPage();
    core.maxSteps = 200;
    for (const letter of "abcdef") {
      page.type(letter);
      await later.pass(1_000);
    }
    await later.pass(5_000);
    expect(core.textOf(FILE)).toBe("one\nabcdef");
    expect(page.notice).toBeUndefined();
    void page.text.save(true);
    await settle();
    core.runSaves();
    expect(core.read(FILE)).toBe("one\nabcdef");
  });

  it("does not take a text that is too long, and takes it when it is shorter again", async () => {
    const { core, later, page } = await openedPage();
    const long = "x".repeat(512 * 1024);
    page.type(long);
    await later.pass(1_000);
    expect(page.notice).toBe("tooLong");
    expect(page.text.isAtRisk).toBe(true);
    expect(await page.text.save(true)).toBe(false);
    page.text.typed({ text: "one\nshort", caret: 9 });
    await later.pass(5_000);
    expect([core.textOf(FILE), page.notice]).toEqual(["one\nshort", undefined]);
  });

  it("is not asked for ever when it refuses", async () => {
    const { core, later, page } = await openedPage();
    vi.spyOn(core.client, "keepChangedFile").mockResolvedValue({
      ok: false,
      error: { kind: "api", code: "NO_SPACE", message: "The disk is full" },
    });
    page.type("a");
    await later.pass(60_000);
    expect(page.text.view().notice).toEqual({ is: "notKept", why: "The disk is full" });
    expect(page.text.isAtRisk).toBe(true);
    expect(core.client.keepChangedFile).toHaveBeenCalledTimes(1);
    vi.mocked(core.client.keepChangedFile).mockRestore();
    page.text.answer("retry");
    await settle();
    expect(core.textOf(FILE)).toBe("one\na");
  });
});

describe("a page that comes again", () => {
  it("has the text with what was typed, without a question", async () => {
    const { core, later, page } = await openedPage();
    page.type("a");
    await later.pass(1_000);
    page.crash();
    const again = new Page(core, later);
    await settle();
    expect([again.state, again.text.text, again.notice]).toEqual(["editing", "one\na", undefined]);
    again.type("b");
    await later.pass(1_000);
    expect(core.textOf(FILE)).toBe("one\nab");
  });

  it("sends what was typed last as it goes, also in the middle of a word", async () => {
    const { core, later, page } = await openedPage();
    page.type("w");
    await settle();
    page.type("o");
    expect([page.text.isUnsent, page.text.isAtRisk]).toEqual([true, false]);
    page.text.leave(20_000);
    page.crash();
    await settle();
    const again = new Page(core, later);
    await settle();
    expect(again.text.text).toBe("one\nwo");
  });

  it("waits until the one before it has gone", async () => {
    const { core, later, page } = await openedPage();
    page.type("a");
    await later.pass(1_000);
    const again = new Page(core, later);
    await settle();
    expect([again.state, again.notice]).toEqual(["opening", undefined]);
    page.crash();
    await later.pass(5_000);
    expect([again.state, again.text.text]).toEqual(["editing", "one\na"]);
  });

  it("asks when much would be lost with it", async () => {
    const { core, page } = await openedPage();
    core.isAway = true;
    page.type("x".repeat(30_000));
    expect(page.text.isAtRisk).toBe(true);
  });

  it("takes up a save that still runs", async () => {
    const { core, later, page } = await openedPage();
    page.type("a");
    void page.text.save(true);
    await settle();
    page.crash();
    const again = new Page(core, later);
    await settle();
    expect(again.text.view().news).toMatchObject({ isSaving: true });
    core.runSaves();
    await settle();
    expect([core.read(FILE), again.text.isUnsaved]).toEqual(["one\na", false]);
  });
});

describe("unsaved changes from another time", () => {
  const left = async () => {
    const { core, later, page } = await openedPage();
    page.type("a");
    await later.pass(1_000);
    page.crash();
    const other = new Page(core, later, { view: "view2" });
    await settle();
    return { core, later, page: other };
  };

  it("are shown and can be gone on with", async () => {
    const { core, later, page } = await left();
    expect(page.text.view()).toMatchObject({
      state: "watching",
      notice: { is: "otherTime" },
      acts: ["goOn", "discard"],
    });
    expect(page.text.text).toBe("one\na");
    page.type("x");
    expect(page.text.text).toBe("one\na");
    page.text.answer("goOn");
    await settle();
    expect([page.state, page.notice]).toEqual(["editing", undefined]);
    page.type("b");
    await later.pass(1_000);
    expect(core.textOf(FILE)).toBe("one\nab");
  });

  it("can be discarded", async () => {
    const { core, page } = await left();
    page.text.answer("discard");
    await settle();
    expect([page.state, page.text.text, core.kept.size]).toEqual(["editing", "one\n", 0]);
  });
});

describe("two views of one file", () => {
  const two = async () => {
    const { core, later, page } = await openedPage();
    page.type("a");
    await later.pass(1_000);
    const other = new Page(core, later, { view: "view2" });
    await settle();
    return { core, later, page, other };
  };

  it("show the text in both, and only one edits it", async () => {
    const { later, page, other } = await two();
    expect(other.text.view()).toMatchObject({
      state: "watching",
      notice: { is: "elsewhere" },
      acts: ["editHere"],
      news: { state: "elsewhere" },
    });
    page.type("b");
    await later.pass(2_000);
    expect([other.state, other.text.text]).toEqual(["watching", "one\nab"]);
  });

  it("go on in the other one when the user wants that", async () => {
    const { core, later, page, other } = await two();
    other.text.answer("editHere");
    await later.pass(1_000);
    expect([other.state, page.state]).toEqual(["editing", "watching"]);
    expect(page.notice).toBe("elsewhere");
    other.type("b");
    await later.pass(1_000);
    expect(core.textOf(FILE)).toBe("one\nab");
    page.text.answer("editHere");
    await later.pass(1_000);
    expect([page.state, page.text.text, other.state]).toEqual(["editing", "one\nab", "watching"]);
  });

  it("lose nothing that was typed as the other one took over", async () => {
    const { core, later, page, other } = await two();
    page.type("mine");
    other.text.answer("editHere");
    await later.pass(1_000);
    expect(page.text.view()).toMatchObject({ notice: { is: "taken" }, acts: ["load", "keep"] });
    expect([page.text.text, page.text.isAtRisk]).toEqual(["one\namine", true]);
    page.text.answer("keep");
    await later.pass(1_000);
    expect(core.textOf(FILE)).toBe("one\namine");
    expect([page.state, page.notice]).toEqual(["editing", undefined]);
  });

  it("say that the changes were discarded in the other one", async () => {
    const { core, later, page, other } = await two();
    other.text.answer("editHere");
    await later.pass(1_000);
    const [kept] = core.kept.values();
    core.end(kept?.file.id ?? "", "discarded");
    await later.pass(1_000);
    expect(other.notice).toBe("discarded");
    expect(other.text.isAtRisk).toBe(true);
    other.text.answer("keep");
    await later.pass(2_000);
    expect(core.textOf(FILE)).toBe("one\na");
    page.crash();
  });
});

describe("a file that another program writes", () => {
  it("is shown as it is now when nothing was typed", async () => {
    const { core, page } = await openedPage();
    core.write(FILE, "other\n");
    page.text.lookAgain();
    await settle();
    expect([page.text.text, page.notice]).toEqual(["other\n", undefined]);
  });

  it("is never overwritten unasked, and the text can take its place", async () => {
    const { core, later, page } = await openedPage();
    page.type("a");
    await later.pass(1_000);
    core.write(FILE, "other\n");
    expect(await page.text.save(true)).toBe(false);
    await settle();
    expect(page.text.view()).toMatchObject({ notice: { is: "changed" }, acts: ["load", "keep"] });
    expect(core.read(FILE)).toBe("other\n");
    page.text.answer("keep");
    await later.pass(2_000);
    expect([core.textOf(FILE), core.read(FILE), core.kept.size]).toEqual(["one\na", "other\n", 1]);
    void page.text.save(true);
    await settle();
    core.runSaves();
    expect(core.read(FILE)).toBe("one\na");
  });

  it("can be loaded, and the text goes then", async () => {
    const { core, later, page } = await openedPage();
    page.type("a");
    await later.pass(1_000);
    core.write(FILE, "other\n");
    page.text.lookAgain();
    await settle();
    page.text.answer("load");
    await settle();
    expect([page.text.text, page.state, page.notice]).toEqual(["other\n", "editing", undefined]);
    expect(core.kept.size).toBe(0);
  });

  it("keeps the changes while the user has not answered yet", async () => {
    const { core, later, page } = await openedPage();
    page.type("a");
    await later.pass(1_000);
    core.write(FILE, "other\n");
    page.text.lookAgain();
    await settle();
    page.type("b");
    await later.pass(1_000);
    expect(page.notice).toBe("changed");
    expect(core.textOf(FILE)).toBe("one\nab");
    expect(page.text.isAtRisk).toBe(false);
  });

  it("after a whole save: what is typed is only in the page until the user answers, which asks before it goes", async () => {
    const { core, later, page } = await openedPage();
    page.type("a");
    void page.text.save(true);
    await settle();
    core.runSaves();
    await settle();
    expect(core.kept.size).toBe(0);
    core.write(FILE, "other\n");
    page.type("b");
    await later.pass(1_000);
    expect(page.notice).toBe("changed");
    page.type("c");
    await later.pass(20_000);
    expect(core.kept.size).toBe(0);
    expect([page.text.text, page.text.isAtRisk]).toEqual(["one\nabc", true]);
    expect(await page.text.keep()).toBe(false);
    expect(core.read(FILE)).toBe("other\n");
    page.text.answer("keep");
    await later.pass(1_000);
    expect([core.textOf(FILE), page.text.isAtRisk]).toEqual(["one\nabc", false]);
  });

  it("is the same again: there is nothing to ask", async () => {
    const { core, later, page } = await openedPage();
    page.type("a");
    await later.pass(1_000);
    core.write(FILE, "other\n");
    page.text.lookAgain();
    await settle();
    core.write(FILE, "one\n");
    page.text.lookAgain();
    await settle();
    expect(page.notice).toBeUndefined();
  });

  it("is written again by a save when it is gone", async () => {
    const { core, later, page } = await openedPage();
    page.type("a");
    await later.pass(1_000);
    core.disk.clear();
    page.text.lookAgain();
    await settle();
    expect(page.text.view()).toMatchObject({ notice: { is: "gone", canSave: true }, acts: ["save"] });
    page.text.answer("save");
    await settle();
    core.runSaves();
    await settle();
    expect([core.read(FILE), page.notice]).toEqual(["one\na", undefined]);
  });

  it("stays in the page when it went before anything was kept", async () => {
    const { core, later, page } = await openedPage();
    core.disk.clear();
    page.type("a");
    await later.pass(30_000);
    expect(page.text.view()).toMatchObject({ notice: { is: "gone", canSave: false }, acts: ["retry"] });
    expect(page.text.isAtRisk).toBe(true);
    expect(await page.text.save(true)).toBe(false);
    core.write(FILE, "one\n");
    page.text.answer("retry");
    await later.pass(1_000);
    expect([core.textOf(FILE), page.notice]).toEqual(["one\na", undefined]);
  });
});

describe("what cannot be edited", () => {
  it("is a file that is not there", async () => {
    const { core, later } = await openedPage();
    core.disk.clear();
    const page = new Page(core, later, { view: "view2" });
    await settle();
    expect(page.text.view()).toMatchObject({ state: "failed", notice: { is: "notThere" }, acts: ["retry"] });
  });

  it("is a file with unsaved changes of bytes, which stay with the editor that made them", async () => {
    const { core, later } = await openedPage();
    const first = {
      ...{ path: FILE, plugin: "fdash.hex", view: "hex", original: fakeDigest(utf8("one\n")) },
      steps: [{ number: 1, at: 0, went: 1, came: "AP8=", kind: "typed" as const, group: 1 }],
    };
    await core.client.keepChangedFile({ body: first });
    const page = new Page(core, later, { view: "view2" });
    await settle();
    expect(page.text.view()).toMatchObject({ state: "failed", notice: { is: "ofBytes" }, acts: ["retry"] });
    const [kept] = [...core.kept.values()];
    expect([kept?.file.claim.view, kept?.steps.length]).toEqual(["hex", 1]);
    core.kept.clear();
    page.text.lookAgain();
    await settle();
    expect([page.state, page.notice, page.text.text]).toEqual(["editing", undefined, "one\n"]);
  });

  it("is a file over 256 KiB, one byte less can be", async () => {
    const { page } = await openedPage("x".repeat(256 * 1024));
    expect(page.state).toBe("editing");
    const { page: large } = await openedPage("x".repeat(256 * 1024 + 1));
    expect(large.text.view()).toMatchObject({
      state: "tooLarge",
      acts: [],
      news: { state: "tooLarge" },
    });
  });

  it("is a text whose logic broke, until it is opened again with what the core has", async () => {
    const { later, page } = await openedPage();
    page.type("a");
    await later.pass(1_000);
    page.logic.isBroken = true;
    page.type("b");
    expect(page.text.view()).toMatchObject({ state: "failed", acts: ["retry"] });
  });
});

describe("any order of what happens", () => {
  /** A small generator, so that a failure can be repeated by its number. */
  const dice = (seed: number) => {
    let state = seed;
    return (sides: number) => {
      state = (Math.imul(state, 1_103_515_245) + 12_345) & 0x7fffffff;
      return (state >> 8) % sides;
    };
  };

  it.each(Array.from({ length: 300 }, (_, seed) => seed + 1))(
    "loses nothing that was typed (%i)",
    async (seed) => {
      const roll = dice(seed);
      const { core, later, page } = await openedPage();
      let typed = "one\n";
      const log: string[] = [];
      for (let turn = 0; turn < 25; turn++) {
        const what = roll(10);
        log.push(`${what}`);
        if (what < 4) {
          page.type(String.fromCharCode(97 + turn));
          typed += String.fromCharCode(97 + turn);
        } else if (what === 4) void page.text.save(true);
        else if (what === 5) core.runSaves(roll(3) === 0 ? "failed" : undefined);
        else if (what === 6) core.lostAnswers = roll(3);
        else if (what === 7) core.isAway = !core.isAway;
        else if (what === 8) {
          if (roll(2) === 0) core.restart();
          core.isAway = false;
          page.text.connected();
        } else await later.pass(roll(3_000));
        if (roll(2) === 0) await settle();
        expect([page.text.text, log.join("")]).toEqual([typed, log.join("")]);
      }
      await settle();
      expect([isSafe(page, typed), log.join(""), page.text.view().notice]).toEqual([
        true,
        log.join(""),
        page.text.view().notice,
      ]);
      // Once the line is back everything reaches the file.
      [core.isAway, core.lostAnswers] = [false, 0];
      page.text.connected();
      await later.pass(30_000);
      core.runSaves();
      await later.pass(5_000);
      const saved = page.text.save(true);
      // One that ran already ends first.
      for (let end = 0; end < 3; end++) {
        await later.pass(5_000);
        core.runSaves();
      }
      expect([await saved, core.read(FILE), log.join("")]).toEqual([true, typed, log.join("")]);
      expect(page.notice).toBeUndefined();
    },
  );

  it.each(Array.from({ length: 300 }, (_, seed) => seed + 1))(
    "keeps the text over reloads and other programs, and their files until the user says so (%i)",
    async (seed) => {
      const roll = dice(seed);
      const { core, later, page: first } = await openedPage();
      let page = first;
      let typed = "one\n";
      /** What another program wrote and the user has not answered yet. */
      let foreign: string | undefined;
      const log: string[] = [];
      for (let turn = 0; turn < 30; turn++) {
        const what = roll(10);
        log.push(`${what}`);
        if (what < 3) {
          page.type(String.fromCharCode(65 + turn));
          typed += String.fromCharCode(65 + turn);
        } else if (what === 3) void page.text.save(true);
        else if (what === 4) core.runSaves();
        else if (what === 5) {
          await settle();
          const isUnsaved = page.text.isUnsaved;
          foreign = `F${turn}\n`;
          core.write(FILE, foreign);
          if (roll(2) === 0) page.text.lookAgain();
          await settle();
          if (!isUnsaved && page.text.text === foreign) [typed, foreign] = [foreign, undefined];
        } else if (what === 6 && page.notice === "changed") {
          page.text.answer("keep");
          foreign = undefined;
          await settle();
        } else if (what === 7 && !page.text.isAtRisk) {
          const isUnsaved = page.text.isUnsaved;
          page.text.leave(20_000);
          page.crash();
          await settle();
          page = new Page(core, later);
          await settle();
          // Whoever has nothing unsaved sees the file.
          if (!isUnsaved) [typed, foreign] = [core.read(FILE) ?? "", undefined];
        } else await later.pass(roll(2_000));
        const told = log.join("");
        if (foreign !== undefined) {
          if (page.text.text === foreign && typed !== foreign) {
            // It was seen before anything was typed.
            [typed, foreign] = [foreign, undefined];
          } else expect([core.read(FILE), told]).toEqual([foreign, told]);
        }
        expect([page.text.text, told]).toEqual([typed, told]);
      }
    },
  );
});
