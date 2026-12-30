import { describe, expect, it } from "vitest";
import { FakeChangedFiles } from "../testing/fake-changed-files.ts";
import { answered } from "./core-answers.ts";
import { FILE, Later, openedPage, Page, settle } from "./editing-bench.ts";

/** A page that shows a file in a place that is only read; `kept`: with "a" typed there at another time. */
async function readOnlyPage(kept?: { readonly view: string }) {
  const [core, later] = [new FakeChangedFiles(), new Later()];
  core.write(FILE, "one\n");
  if (kept !== undefined) {
    const before = new Page(core, later, kept);
    await settle();
    before.type("a");
    await settle();
    before.crash();
  }
  core.isReadOnly = true;
  const page = new Page(core, later, { view: "here" });
  await settle();
  return { core, later, page };
}

describe("a text that cannot be changed where it is", () => {
  it("is only read, which is said before anything is typed", async () => {
    const { core, page } = await readOnlyPage();
    expect(page.text.view()).toMatchObject({
      state: "readOnly",
      notice: { is: "readOnly" },
      acts: [],
      news: { state: "readOnly" },
    });
    page.type("a");
    await settle();
    expect([page.text.isUnsaved, page.text.isAtRisk, core.kept.size]).toEqual([false, false, 0]);
    expect(await page.text.save(true)).toBe(false);
  });

  it("can be edited once it can be written, when the user comes back", async () => {
    const { core, page } = await readOnlyPage();
    core.isReadOnly = false;
    page.text.lookAgain();
    await settle();
    expect([page.state, page.stage.shown, page.notice]).toEqual(["editing", "one\n", undefined]);
  });

  it("is not opened while nobody can say how it is", async () => {
    const [core, later] = [new FakeChangedFiles(), new Later()];
    core.write(FILE, "one\n");
    core.files.isReadOnly = async () => undefined;
    const page = new Page(core, later);
    await later.pass(5_000);
    expect([page.state, page.notice]).toEqual(["opening", "notOpened"]);
  });

  it.each(["another", "here"])(
    "shows what the view %s left unsaved, to be read or discarded",
    async (view) => {
      const { core, page } = await readOnlyPage({ view });
      expect(page.text.text).toBe("one\na");
      expect(page.text.view()).toMatchObject({
        state: "watching",
        notice: { is: "readOnly", since: [...core.kept.values()][0]?.file.changedAt },
        acts: ["discard"],
      });
      expect(core.asked).not.toContain("discard");
      page.text.answer("discard");
      await settle();
      expect([core.kept.size, page.state, core.read(FILE)]).toEqual([0, "readOnly", "one\n"]);
    },
  );

  it("goes on with what was left when it can be written again", async () => {
    const { core, page } = await readOnlyPage({ view: "another" });
    core.isReadOnly = false;
    page.text.connected();
    await settle();
    expect(page.text.view()).toMatchObject({ notice: { is: "otherTime" }, acts: ["goOn", "discard"] });
  });

  it("keeps what is typed already, and says why a save is refused", async () => {
    const { core, page } = await openedPage();
    page.type("a");
    await settle();
    core.client.saveChangedFile = async () => ({
      ok: false,
      error: {
        kind: "api",
        code: "VALIDATION_ERROR",
        message: "The plan is not valid",
        details: { issues: [{ code: "ROOT_READ_ONLY", message: "The root is read-only" }] },
      },
    });
    expect(await page.text.save(true)).toBe(false);
    expect(page.text.view().notice).toEqual({ is: "notSaved", reason: "readOnly" });
    expect([page.text.text, core.textOf(FILE)]).toEqual(["one\na", "one\na"]);
  });

  it("says of another plan that is refused what is wrong with it", async () => {
    const details = { issues: [{ code: "NOT_A_FILE", message: "It is a folder" }] };
    const error = {
      kind: "api",
      code: "VALIDATION_ERROR",
      message: "The plan is not valid",
      details,
    } as const;
    const answer = await answered(Promise.resolve({ ok: false, error }));
    expect(answer).toEqual({ refusal: { is: "refused", why: "It is a folder" } });
  });
});
