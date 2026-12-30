import type { VfsPathDto } from "@fdash-app/contracts";
import { describe, expect, it } from "vitest";
import type { CoreSignal } from "../ports/core-client.ts";
import { FakeChangedFiles } from "../testing/fake-changed-files.ts";
import { FakeEditLogic, fakeDigest, utf8 } from "../testing/fake-edit-logic.ts";
import type { UnsavedChanges } from "../workspace/unsaved-tabs.ts";
import { ChangedText } from "./changed-text.ts";
import { ChangedTexts } from "./changed-texts.ts";
import { Later, settle } from "./editing-bench.ts";
import { viewOf } from "./ports.ts";

const file = (name: string): VfsPathDto => ({ rootId: "work", segments: [name] });

function setup() {
  const [core, later] = [new FakeChangedFiles(), new Later()];
  const tabs = new Set(["t1", "t2"]);
  const unsaved = new Map<string, UnsavedChanges>();
  const reports: (readonly string[])[] = [];
  let listener: ((signal: CoreSignal) => void) | undefined;
  core.subscribe((payload) => listener?.({ type: "event", message: event(payload) }));
  const texts: ChangedTexts = new ChangedTexts({
    client: {
      subscribe: (heard) => {
        listener = heard;
        return () => {
          listener = undefined;
        };
      },
      reportChangedFilesInUse: (ids) => reports.push(ids),
    },
    unsaved: {
      tell: (tabId, changes) => {
        if (changes === null) unsaved.delete(tabId);
        else unsaved.set(tabId, changes);
      },
    },
    hasTab: (tabId) => tabs.has(tabId),
  });
  let views = 0;
  const logics = new Map<string, FakeEditLogic>();
  const open = (tabId: string, name: string) => {
    const path = file(name);
    if (core.read(path) === undefined) core.write(path, `${name}\n`);
    return texts.of({ tabId, element: "text", path }, (rescued) => {
      views += 1;
      const logic = new FakeEditLogic();
      logics.set(name, logic);
      return new ChangedText({
        client: core.client,
        logic,
        rescued,
        files: core.files,
        path,
        plugin: "fdash.editor",
        view: viewOf(name, `${views}`),
        name,
        encoding: undefined,
        byte: 0,
        schedule: later.schedule,
        preview: () => true,
        onChange: texts.changed,
      });
    });
  };
  const type = (text: ChangedText, letters: string) =>
    text.typed({ text: text.text + letters, caret: text.text.length + letters.length });
  return { core, later, logics, tabs, unsaved, reports, texts, open, type, signal: () => listener };
}

const event = (payload: Parameters<ChangedText["heard"]>[0]) =>
  ({ type: "changedFile.changed", payload }) as Extract<CoreSignal, { type: "event" }>["message"];

describe("the texts that a window edits", () => {
  it("stay as they are behind other tabs, with their undo", async () => {
    const { texts, open, type } = setup();
    const text = open("t1", "a");
    const hide = texts.shown(text);
    await settle();
    type(text, "x");
    hide();
    expect(open("t1", "a")).toBe(text);
    expect(open("t2", "a")).not.toBe(text);
    expect(text.view().news).toMatchObject({ canUndo: true });
  });

  it("mark their tab, and one question saves, keeps or discards them all", async () => {
    const { core, unsaved, open, type } = setup();
    const [a, b] = [open("t1", "a"), open("t1", "b")];
    await settle();
    type(a, "x");
    type(b, "y");
    expect([...unsaved.keys()]).toEqual(["t1"]);
    expect(await unsaved.get("t1")?.keep()).toBe(true);
    expect([core.textOf(file("a")), core.textOf(file("b"))]).toEqual(["a\nx", "b\ny"]);
    const saved = unsaved.get("t1")?.save();
    await settle();
    core.runSaves();
    expect(await saved).toBe(true);
    expect([core.read(file("a")), core.read(file("b"))]).toEqual(["a\nx", "b\ny"]);
    expect(unsaved.size).toBe(0);
    type(a, "z");
    expect(await unsaved.get("t1")?.discard()).toBe(true);
    await settle();
    expect([a.text, unsaved.size]).toEqual(["a\nx", 0]);
  });

  it("say that not all could be saved", async () => {
    const { core, unsaved, open, type } = setup();
    const text = open("t1", "a");
    await settle();
    type(text, "x");
    core.isAway = true;
    expect(await unsaved.get("t1")?.save()).toBe(false);
    expect(await unsaved.get("t1")?.keep()).toBe(false);
    expect(unsaved.size).toBe(1);
  });

  it("tell the core which it shows, once for each change", async () => {
    const { core, reports, tabs, texts, open, type } = setup();
    const text = open("t1", "a");
    await settle();
    expect(reports).toEqual([]);
    type(text, "x");
    await settle();
    const [id = ""] = core.kept.keys();
    expect(reports).toEqual([[id]]);
    tabs.delete("t1");
    texts.tabsChanged();
    await settle();
    expect(reports).toEqual([[id], []]);
    expect(core.textOf(file("a"))).toBe("a\nx");
  });

  it("give the core all that was typed before they go with their tab", async () => {
    const { core, tabs, texts, open, type } = setup();
    const text = open("t1", "a");
    await settle();
    type(text, "x");
    await settle();
    type(text, "y");
    tabs.delete("t1");
    texts.tabsChanged();
    texts.tabsChanged();
    await settle();
    expect(core.textOf(file("a"))).toBe("a\nxy");
  });

  it("stay until the core has all when their tab went to another window, and the page asks before it goes", async () => {
    const { core, later, tabs, texts, open, type } = setup();
    const text = open("t1", "a");
    await settle();
    type(text, "x");
    await settle();
    core.isAway = true;
    type(text, "y");
    tabs.delete("t1");
    texts.tabsChanged();
    await later.pass(5_000);
    expect([text.text, texts.isAtRisk]).toEqual(["a\nxy", true]);
    core.isAway = false;
    await later.pass(20_000);
    expect([core.textOf(file("a")), texts.isAtRisk]).toEqual(["a\nxy", false]);
    expect(texts.known({ tabId: "t1", element: "text", path: file("a") })).toBeUndefined();
  });

  it("do not leave with their tab what the core does not have", async () => {
    const { core, tabs, texts, unsaved, open } = setup();
    const text = open("t1", "a");
    await settle();
    core.isAway = true;
    text.typed({ text: "x", caret: 1 });
    expect([unsaved.get("t1")?.isKept(), await unsaved.get("t1")?.keep()]).toEqual([false, false]);
    tabs.delete("t1");
    texts.tabsChanged();
    await settle();
    expect(texts.isAtRisk).toBe(true);
    expect(texts.known({ tabId: "t1", element: "text", path: file("a") })).toBe(text);
  });

  it("have one limit together for what they send as the page goes", async () => {
    const { core, texts, open, type } = setup();
    const [a, b] = [open("t1", "a"), open("t2", "b")];
    await settle();
    type(a, "x");
    type(b, "x");
    await settle();
    type(a, "y".repeat(6_000));
    expect(texts.isAtRisk).toBe(false);
    type(b, "y".repeat(6_000));
    expect([a.isAtRisk, b.isAtRisk, texts.isAtRisk]).toEqual([false, false, true]);
    core.asked.length = 0;
    texts.leave();
    await settle();
    expect(core.asked.filter((route) => route === "steps")).toHaveLength(1);
  });

  it("go on with what was typed after their logic broke, also over a file that is another one by now", async () => {
    for (const written of [undefined, "other\n"]) {
      const { core, later, logics, unsaved, texts, open, type } = setup();
      const text = open("t1", "a");
      await settle();
      const logic = logics.get("a");
      if (logic === undefined) throw new Error("not opened");
      logic.isBroken = true;
      type(text, "x");
      expect([text.view().state, text.isUnsaved, texts.isAtRisk]).toEqual(["failed", true, true]);
      expect([unsaved.has("t1"), await text.save(true), await text.keep()]).toEqual([true, false, false]);
      if (written !== undefined) core.write(file("a"), written);
      const again = open("t1", "a");
      expect(again).not.toBe(text);
      await later.pass(1_000);
      expect([again.text, again.view().notice?.is]).toEqual([
        "a\nx",
        written === undefined ? undefined : "changed",
      ]);
      if (written === undefined) expect(core.textOf(file("a"))).toBe("a\nx");
      else expect([core.read(file("a")), texts.isAtRisk]).toEqual([written, true]);
    }
  });

  it("go on over the changes of another view only when the user says so, after their logic broke", async () => {
    const { core, logics, open, type } = setup();
    const text = open("t1", "a");
    await settle();
    const logic = logics.get("a");
    if (logic !== undefined) logic.isBroken = true;
    type(text, "x");
    const other = new FakeEditLogic();
    other.open({ bytes: utf8("a\n"), encoding: "utf-8", number: 0, steps: [] });
    const { steps } = other.typed("a\nb");
    const first = { path: file("a"), plugin: "p", view: "w_1", original: fakeDigest(utf8("a\n")) };
    await core.client.keepChangedFile({ body: { ...first, encoding: "utf-8", steps } });
    const again = open("t1", "a");
    await settle();
    expect([again.text, again.view().notice?.is, core.textOf(file("a"))]).toEqual(["a\nx", "taken", "a\nb"]);
    again.answer("keep");
    await settle();
    expect(core.textOf(file("a"))).toBe("a\nx");
  });

  it("can be given up after their logic broke", async () => {
    const { core, logics, unsaved, open, type } = setup();
    const text = open("t1", "a");
    await settle();
    type(text, "x");
    await settle();
    const logic = logics.get("a");
    if (logic !== undefined) logic.isBroken = true;
    type(text, "y");
    expect(await unsaved.get("t1")?.discard()).toBe(true);
    expect([core.kept.size, unsaved.size, open("t1", "a").text]).toEqual([0, 0, ""]);
  });

  it("are not all kept when nothing is unsaved in them", async () => {
    const { texts, open, type } = setup();
    const changed = open("t1", "changed");
    const drawn = open("t1", "drawn");
    texts.shown(drawn);
    await settle();
    type(changed, "x");
    const old = open("t1", "old");
    for (const name of ["b", "c", "d", "e"]) open("t2", name);
    expect(open("t1", "changed")).toBe(changed);
    expect(open("t1", "drawn")).toBe(drawn);
    expect(open("t1", "old")).not.toBe(old);
  });

  it("hear the events of the core and look again when the line was broken", async () => {
    const { core, open, type, signal } = setup();
    const text = open("t1", "a");
    await settle();
    type(text, "x");
    void text.save(true);
    await settle();
    core.runSaves();
    await settle();
    expect(text.isUnsaved).toBe(false);
    core.write(file("a"), "other\n");
    signal()?.({ type: "resync" });
    await settle();
    expect(text.text).toBe("other\n");
  });

  it("look at the files that are shown when the user comes back to the window", async () => {
    const { core, texts, open } = setup();
    const [shown, hidden] = [open("t1", "a"), open("t2", "b")];
    texts.shown(shown);
    await settle();
    core.write(file("a"), "other\n");
    core.write(file("b"), "other\n");
    texts.lookAgain();
    await settle();
    expect([shown.text, hidden.text]).toEqual(["other\n", "b\n"]);
    texts.shown(hidden);
    await settle();
    expect(hidden.text).toBe("other\n");
  });

  it("ask before the page goes only while something would be lost", async () => {
    const { core, later, texts, open, type } = setup();
    const text = open("t1", "a");
    await settle();
    expect(texts.isAtRisk).toBe(false);
    core.isAway = true;
    type(text, "x");
    await later.pass(1_000);
    expect(texts.isAtRisk).toBe(true);
    core.isAway = false;
    texts.comeBack();
    await settle();
    expect(texts.isAtRisk).toBe(false);
  });
});
