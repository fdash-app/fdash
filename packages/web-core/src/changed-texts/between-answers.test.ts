import { describe, expect, it } from "vitest";
import { fakeDigest, utf8 } from "../testing/fake-edit-logic.ts";
import { FILE, openedPage, Page, settle } from "./editing-bench.ts";

type Opened = Awaited<ReturnType<typeof openedPage>>;

/** Runs `act` once, after the core did what this route asks and before its answer comes. */
function during(core: Opened["core"], route: string, act: () => void): void {
  core.beforeAnswer = (asked) => {
    if (asked !== route) return;
    core.beforeAnswer = undefined;
    act();
  };
}

async function saved({ core, later }: Pick<Opened, "core" | "later">, page: Page): Promise<boolean> {
  const isSaved = page.text.save(true);
  for (let end = 0; end < 3; end++) {
    await later.pass(5_000);
    core.runSaves();
  }
  await settle();
  return isSaved;
}

/** All that happens while the page waits for an answer. A text that is typed on is never replaced, and a save says the truth. */
describe("what happens between two answers", () => {
  it("another view saves, and the text that is kept over it is the one that is written", async () => {
    const opened = await openedPage();
    const { core, later, page: a } = opened;
    a.type("ab");
    await later.pass(1_000);
    const b = new Page(core, later, { view: "view2" });
    await settle();
    b.text.answer("editHere");
    a.type("c");
    await settle();
    expect(a.notice).toBe("taken");
    void b.text.save(true);
    await settle();
    core.runSaves();
    await settle();
    expect(core.read(FILE)).toBe("one\nab");
    a.text.answer("keep");
    await later.pass(1_000);
    expect(core.textOf(FILE)).toBe("one\nabc");
    expect([await saved(opened, a), core.read(FILE), a.text.text]).toEqual([true, "one\nabc", "one\nabc"]);
  });

  it("a save ends while one step is to take the place of too many", async () => {
    const opened = await openedPage();
    const { core, later, page } = opened;
    page.type("a");
    void page.text.save(true);
    await settle();
    core.maxSteps = 100;
    page.type("b");
    await later.pass(1_500);
    core.runSaves();
    await later.pass(5_000);
    expect([core.read(FILE), core.textOf(FILE), page.notice]).toEqual(["one\na", "one\nab", undefined]);
    expect([await saved(opened, page), core.read(FILE)]).toEqual([true, "one\nab"]);
  });

  it("the core refuses to write another text than the one that is shown, and the next save has it", async () => {
    const opened = await openedPage();
    const { core, page } = opened;
    page.type("a");
    await settle();
    // As a mistake anywhere in between would do it.
    for (const kept of core.kept.values()) kept.steps = kept.steps.map((step) => ({ ...step, came: "7a" }));
    expect(core.textOf(FILE)).toBe("one\nz");
    expect(await page.text.save(true)).toBe(false);
    expect(page.text.view().notice).toMatchObject({ is: "notSaved", reason: "failed" });
    expect([core.read(FILE), page.text.text, page.text.isUnsaved]).toEqual(["one\n", "one\na", true]);
    expect([await saved(opened, page), core.read(FILE)]).toEqual([true, "one\na"]);
  });

  it("a preview that is gone without a word is asked for again by the next save", async () => {
    const { core, page } = await openedPage();
    core.hasPreview = true;
    page.type("a");
    void page.text.save(true);
    await settle();
    core.expirePlans();
    void page.text.save(true);
    await settle();
    expect(page.plans).toHaveLength(2);
    // One that is still there is shown once more.
    void page.text.save(true);
    await settle();
    expect(page.plans[2]).toEqual(page.plans[1]);
    core.runSaves();
    await settle();
    expect(core.read(FILE)).toBe("one\na");
  });

  it("letters are typed while the text of another view comes", async () => {
    const { core, later, page: a } = await openedPage();
    const b = new Page(core, later, { view: "view2" });
    await settle();
    during(core, "get", () => a.type("x"));
    b.type("b");
    await settle();
    expect([a.text.text, a.notice, a.text.isAtRisk]).toEqual(["one\nx", "taken", true]);
    a.text.answer("keep");
    await settle();
    expect(core.textOf(FILE)).toBe("one\nx");
  });

  it("letters are typed while it turns out that nobody can read the changes, or that the file is too large", async () => {
    const first = {
      ...{ path: FILE, plugin: "fdash.hex", view: "hex", original: fakeDigest(utf8("one\n")) },
      steps: [{ number: 1, at: 0, went: 1, came: "AP8=", kind: "typed" as const, group: 1 }],
    };
    const { core, page } = await openedPage();
    during(core, "list", () => page.type("x"));
    await core.client.keepChangedFile({ body: first });
    await settle();
    expect([page.state, page.text.text, page.notice]).toEqual(["editing", "one\nx", "taken"]);

    for (const [content, notice] of [
      ["x".repeat(256 * 1024 + 1), "changed"],
      [undefined, "gone"],
    ] as const) {
      const { core, page } = await openedPage();
      const stop = core.subscribe(() => {
        stop();
        core.kept.clear();
        if (content === undefined) core.disk.clear();
        else core.write(FILE, content);
      });
      during(core, "read", () => page.type("x"));
      await core.client.keepChangedFile({ body: first });
      await settle();
      expect([page.state, page.text.text, page.notice]).toEqual(["editing", "one\nx", notice]);
    }
  });

  it("letters are typed while the file of another program is loaded by itself", async () => {
    for (const route of ["discard", "read"]) {
      const { core, later, page } = await openedPage();
      page.type("a");
      await settle();
      page.text.turn("undo");
      await later.pass(1_000);
      core.write(FILE, "other\n");
      during(core, route, () => page.type("x"));
      page.text.lookAgain();
      await settle();
      expect([page.text.text, page.notice]).toEqual(["one\nx", "changed"]);
      await later.pass(1_000);
      expect(page.text.isAtRisk || core.textOf(FILE) === "one\nx").toBe(true);
    }
  });

  it("nothing can be typed while the user discards the text, and it goes on when that fails", async () => {
    const { core, page } = await openedPage();
    page.type("a");
    await settle();
    const states: string[] = [];
    during(core, "discard", () => {
      states.push(page.state);
      page.type("x");
    });
    expect(await page.text.discard()).toBe(true);
    await settle();
    expect([states, page.text.text, page.stage.shown]).toEqual([["opening"], "one\n", "one\n"]);
    page.type("b");
    await settle();
    core.isAway = true;
    const isDiscarded = page.text.discard();
    expect(page.state).toBe("opening");
    expect(await isDiscarded).toBe(false);
    await settle();
    expect([page.state, page.text.text, page.text.isUnsaved]).toEqual(["editing", "one\nb", true]);
  });

  it("the page asks before it goes from the moment a save is asked for", async () => {
    const { core, page } = await openedPage();
    page.type("a");
    await settle();
    let isAtRisk: boolean | undefined;
    during(core, "save", () => {
      page.type("b");
      isAtRisk = page.text.isAtRisk;
    });
    void page.text.save(true);
    await settle();
    expect(isAtRisk).toBe(true);
  });

  it("another program writes the same text, and the next save gets the rest into the file", async () => {
    const opened = await openedPage();
    const { core, page } = opened;
    page.type("d");
    await settle();
    core.write(FILE, "one\nd");
    page.type("e");
    expect([await saved(opened, page), core.read(FILE), page.notice]).toEqual([true, "one\nde", undefined]);
  });

  it("an older text of its own comes back into the file: that is a change of somebody else", async () => {
    const opened = await openedPage();
    const { core, later, page } = opened;
    page.type("a");
    expect(await saved(opened, page)).toBe(true);
    core.write(FILE, "one\n");
    page.type("b");
    await later.pass(1_000);
    page.text.lookAgain();
    await settle();
    expect([page.text.text, page.notice]).toEqual(["one\nab", "changed"]);
  });

  it("two windows with the same tab type at the same time: no letter of one gets into the text of the other", async () => {
    const { core, later, page: a } = await openedPage();
    // The stored layout names the view in both.
    const b = new Page(core, later);
    await settle();
    a.type("a");
    b.type("b");
    await later.pass(3_000);
    a.type("A");
    b.type("B");
    await later.pass(3_000);
    expect([core.textOf(FILE), a.text.text, a.notice]).toEqual(["one\naA", "one\naA", undefined]);
    expect([b.text.text, b.notice, b.text.isAtRisk]).toEqual(["one\nbB", "taken", true]);
  });

  it("the answer to the first steps is lost, and they are others by the time they go again", async () => {
    const opened = await openedPage();
    const { core, later, page } = opened;
    core.lostAnswers = 1;
    page.type("a");
    await settle();
    page.type("b");
    for (const kept of core.kept.values()) kept.steps = kept.steps.map((step) => ({ ...step, group: 9 }));
    await later.pass(5_000);
    expect([core.textOf(FILE), page.notice, page.text.isAtRisk]).toEqual(["one\nab", undefined, false]);
  });

  it("another view begins with changes that were undone at another time, just as they are cleared away", async () => {
    const { core, later, page: a } = await openedPage();
    a.type("a");
    await settle();
    a.text.turn("undo");
    await later.pass(1_000);
    const [kept] = core.kept.values();
    const b = new Page(core, later, { view: "view2" });
    // The first page is gone without a word.
    core.inUse = [];
    during(core, "get", () => {
      if (kept !== undefined) kept.file = { ...kept.file, claim: { id: "other", view: "view3" } };
    });
    await settle();
    expect(core.kept.size).toBe(1);
    b.crash();
  });

  it("the user discards twice while the core is away, and what they type then is not discarded later", async () => {
    const { core, later, page } = await openedPage();
    page.type("a");
    await settle();
    core.isAway = true;
    void page.text.discard();
    void page.text.discard();
    await settle();
    page.type("b");
    core.isAway = false;
    await later.pass(30_000);
    expect([page.text.text, core.textOf(FILE)]).toEqual(["one\nab", "one\nab"]);
  });

  it("more is typed without the core than it keeps of steps: one step has all", async () => {
    const { core, later, page } = await openedPage();
    core.isAway = true;
    for (const letter of "abcdefgh") page.type(letter);
    await settle();
    core.maxSteps = 200;
    core.isAway = false;
    await later.pass(5_000);
    expect([core.textOf(FILE), page.notice]).toEqual(["one\nabcdefgh", undefined]);
  });

  it("the save of another view ends, and its number says nothing about the letters here", async () => {
    const { core, later, page: a } = await openedPage();
    a.type("ab");
    await settle();
    const b = new Page(core, later, { view: "view2" });
    await settle();
    b.text.answer("editHere");
    a.type("c");
    await settle();
    // One step, so that both have the same number.
    b.type("xy");
    void b.text.save(true);
    await settle();
    // The claim is taken and its answer lost, so what is kept looks like an own record.
    core.lostAnswers = 1;
    a.text.answer("keep");
    await later.pass(1_500);
    core.runSaves();
    await later.pass(5_000);
    expect([core.read(FILE), a.text.text]).toEqual(["one\nabxy", "one\nabc"]);
    expect([a.text.isUnsaved, a.notice]).toEqual([true, "changed"]);
  });

  it("the user discards what another view typed, and it typed more that they have not seen", async () => {
    const { core, later, page: a } = await openedPage();
    a.type("a");
    await settle();
    core.inUse = [];
    const b = new Page(core, later, { view: "view2" });
    await settle();
    expect(b.notice).toBe("otherTime");
    during(core, "steps", () => b.text.answer("discard"));
    a.type("b");
    await later.pass(1_000);
    expect(core.refused).toEqual(["claimed"]);
    expect([core.textOf(FILE), b.text.text]).toEqual(["one\nab", "one\nab"]);
  });

  it("another view saves while the text that is kept over it goes to the core, and a letter is typed", async () => {
    const { core, later, page: a } = await openedPage();
    a.type("ab");
    await later.pass(1_000);
    const b = new Page(core, later, { view: "view2" });
    await settle();
    b.text.answer("editHere");
    a.type("c");
    await settle();
    expect(a.notice).toBe("taken");
    void b.text.save(true);
    await settle();
    core.runSaves();
    await settle();
    a.text.answer("keep");
    let isSaved: Promise<boolean> | undefined;
    during(core, "keep", () => {
      isSaved = a.text.save(true);
      a.type("d");
    });
    await later.pass(5_000);
    core.runSaves();
    await settle();
    expect([await isSaved, a.notice]).toEqual([true, undefined]);
    expect([core.read(FILE), a.text.text]).toEqual(["one\nabcd", "one\nabcd"]);
    expect(core.refused).not.toContain("textDiffers");
  });

  it("a save ends while one step is to take the place of too many, and the next one is wanted already", async () => {
    const opened = await openedPage();
    const { core, later, page } = opened;
    page.type("a");
    void page.text.save(true);
    await settle();
    core.maxSteps = 100;
    page.type("b");
    const isSaved = page.text.save(true);
    during(core, "keep", () => {
      page.type("c");
      core.runSaves();
    });
    await later.pass(5_000);
    core.runSaves();
    await settle();
    expect([await isSaved, core.refused.includes("textDiffers"), page.notice]).toEqual([
      true,
      false,
      undefined,
    ]);
    expect(core.read(FILE)?.startsWith("one\nab")).toBe(true);
  });

  it("the logic breaks while the file is looked at, and what was typed is still there to go on with", async () => {
    for (const route of ["read", "discard"]) {
      const { core, later, page } = await openedPage();
      page.type("a");
      await settle();
      page.text.turn("undo");
      await later.pass(1_000);
      core.write(FILE, "other\n");
      during(core, route, () => {
        page.logic.isBroken = true;
        page.type("x");
        page.logic.isBroken = false;
      });
      page.text.lookAgain();
      await settle();
      expect([page.state, page.text.text, page.text.rescued?.text]).toEqual(["failed", "one\nx", "one\nx"]);
      // The user comes back to the window.
      page.text.lookAgain();
      await settle();
      expect([page.state, page.text.rescued?.text]).toEqual(["failed", "one\nx"]);
    }
  });

  it("a text whose logic broke is discarded while its first steps go to the core", async () => {
    for (const isLost of [false, true]) {
      const { core, page } = await openedPage();
      let isDiscarded: Promise<boolean> | undefined;
      during(core, "keep", () => {
        if (isLost) core.lostAnswers = 1;
        page.logic.isBroken = true;
        page.type("b");
        isDiscarded = page.text.discard();
      });
      page.type("a");
      await settle();
      expect([await isDiscarded, core.kept.size, page.text.isUnsaved]).toEqual([true, 0, false]);
    }
  });

  it("a text whose logic broke stays when the core cannot be reached to discard it", async () => {
    const { core, page } = await openedPage();
    let isDiscarded: Promise<boolean> | undefined;
    during(core, "keep", () => {
      core.isAway = true;
      page.logic.isBroken = true;
      page.type("b");
      isDiscarded = page.text.discard();
    });
    page.type("a");
    await settle();
    expect([await isDiscarded, core.kept.size, page.text.isUnsaved]).toEqual([false, 1, true]);
  });

  it("the user saves again while the preview is open: it stays, or shows the newer plan", async () => {
    const { core, page } = await openedPage();
    core.hasPreview = true;
    page.type("a");
    void page.text.save(false);
    await settle();
    const [first] = page.plans;
    void page.text.save(false);
    await settle();
    expect([page.shownPlan, page.notice]).toEqual([first?.id, undefined]);
    page.type("b");
    const isSaved = page.text.save(false);
    await settle();
    expect([page.shownPlan === first?.id, page.shownPlan, page.notice]).toEqual([
      false,
      page.plans.at(-1)?.id,
      undefined,
    ]);
    core.runSaves();
    await settle();
    expect([await isSaved, core.read(FILE)]).toEqual([true, "one\nab"]);
  });

  it("a file that was too large is opened once it is not any more", async () => {
    const { core, page } = await openedPage("x".repeat(256 * 1024 + 1));
    expect(page.state).toBe("tooLarge");
    core.write(FILE, "small\n");
    page.text.lookAgain();
    await settle();
    expect([page.state, page.text.text, page.stage.shown]).toEqual(["editing", "small\n", "small\n"]);
  });
});
