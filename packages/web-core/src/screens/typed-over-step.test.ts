import type { ScreenElement } from "@fdash-app/contracts";
import { describe, expect, it } from "vitest";
import { type Bench, crash, started } from "../testing/screen-bench.ts";
import { isAskedStill } from "./asked-press.ts";

/** Everything a plugin takes a text by: the drawing it was typed into, and the text. */
const said = (bench: Bench) =>
  bench.said.flatMap((one) => (one.type === "change" || one.type === "edit" ? [[one.seen, one.value]] : []));
const shown = (bench: Bench) =>
  [...(bench.client.session?.view.drafts.values() ?? [])].map((one) => one.value);

/** The plugin draws again without having heard more than up to `answers`. */
async function drawn(bench: Bench, version: number, answers: number, elements: ScreenElement[] = []) {
  bench.tell("s1", { update: { version, answers, elements } });
  await bench.settle();
}

const year: ScreenElement = { type: "textField", id: "0", label: "Year", value: "", kind: "number" };
const table: ScreenElement = {
  type: "table",
  id: "1",
  label: "Lines",
  columns: [{ key: "Mark", title: "Mark", editable: true }],
  rowCount: 1,
};
const cell = { table: "1", row: "a", column: "Mark" };

const showing = (id: number) => ({
  id,
  name: "showing" as const,
  path: { rootId: "home", segments: [`${id}.txt`] },
});

/** The SDK refuses what was typed before the first drawing of the next file, by its `seen`. */
describe("a text that the user goes on typing while the plugin draws", () => {
  it("is of the drawing in which it was begun until it is answered, and the next one is of what shows then", async () => {
    const bench = await started();
    const type = (text: string) => bench.client.session?.change("0", text);
    type("a");
    await drawn(bench, 2, 0);
    type("ab");
    type("abc");
    await drawn(bench, 3, 1);
    // What was held back goes on with it.
    type("abcd");
    await drawn(bench, 4, 2);
    await drawn(bench, 5, 3);
    expect(said(bench)).toEqual([
      [1, "a"],
      [1, "abc"],
      [1, "abcd"],
    ]);
    expect(shown(bench)).toEqual([]);
    type("n");
    await bench.settle();
    expect(said(bench).at(-1)).toEqual([5, "n"]);
  });

  it("is so in a cell too", async () => {
    const bench = await started();
    const root: ScreenElement = { type: "screen", id: "root", children: ["0", "1"] };
    await drawn(bench, 2, 0, [root, table]);
    bench.client.session?.edit(cell, "a");
    await drawn(bench, 3, 0);
    bench.client.session?.edit(cell, "ab");
    await drawn(bench, 4, 1);
    await drawn(bench, 5, 2);
    bench.client.session?.edit(cell, "n");
    await bench.settle();
    expect(said(bench)).toEqual([
      [2, "a"],
      [2, "ab"],
      [5, "n"],
    ]);
  });

  it("is so when the plugin never heard of its beginning, which was no number", async () => {
    const bench = await started();
    await drawn(bench, 2, 0, [year]);
    bench.client.session?.change("0", "19x");
    await drawn(bench, 3, 0);
    bench.client.session?.change("0", "19");
    await bench.settle();
    expect(said(bench)).toEqual([[2, "19"]]);
  });

  it("begins anew after a refusal that leaves it in the field, so that the user can put it right", async () => {
    const bench = await started();
    bench.client.session?.change("0", "a");
    await drawn(bench, 2, 1, [
      { type: "textField", id: "0", label: "Name", value: "", refused: true, error: "No" },
    ]);
    expect(shown(bench)).toEqual(["a"]);
    bench.client.session?.change("0", "ab");
    await bench.settle();
    expect(said(bench)).toEqual([
      [1, "a"],
      [2, "ab"],
    ]);
  });
});

describe("a viewer that shows another file", () => {
  const refused: ScreenElement = {
    type: "textField",
    id: "0",
    label: "Name",
    value: "",
    refused: true,
    error: "Too short",
  };
  const name: ScreenElement = { type: "textField", id: "0", label: "Name", value: "" };
  const notices = (bench: Bench) => bench.client.snapshot().view?.notices;
  const stepped = async (bench: Bench, version: number, answers: number, elements: ScreenElement[] = []) => {
    bench.tell("s1", { update: { version, answers, elements, calls: [showing(1)] } });
    await bench.settle();
  };
  const enter = (bench: Bench) => bench.client.session?.act({ type: "submit", id: "0" });

  it("gets no Enter whose text was begun in the file before, typed on or not", async () => {
    for (const typed of ["of a", undefined]) {
      const bench = await started();
      bench.client.session?.change("0", "of");
      await stepped(bench, 2, 0);
      if (typed !== undefined) bench.client.session?.change("0", typed);
      enter(bench);
      await drawn(bench, 3, 3);
      enter(bench);
      await bench.settle();
      const submits = bench.said.filter(({ type }) => type === "submit");
      expect(submits.map((one) => "seen" in one && one.seen)).toEqual([1, 3]);
    }
  });

  it("does not keep a refused text of the one before, and tells it once", async () => {
    const bench = await started();
    bench.client.session?.change("0", "of a");
    await drawn(bench, 2, 1, [refused]);
    await drawn(bench, 3, 1);
    expect(shown(bench)).toEqual(["of a"]);
    await stepped(bench, 4, 1, [name]);
    await drawn(bench, 5, 1);
    expect(shown(bench)).toEqual([]);
    expect(notices(bench)).toMatchObject([{ kind: "notStored", label: "Name", text: "of a" }]);
    bench.client.session?.change("0", "of b");
    await bench.settle();
    expect(said(bench).at(-1)).toEqual([5, "of b"]);
  });

  it("does not keep one that never was sent, and takes what is typed for it", async () => {
    const bench = await started();
    await drawn(bench, 2, 0, [year]);
    bench.client.session?.change("0", "19x");
    await stepped(bench, 3, 0);
    expect(shown(bench)).toEqual([]);
    expect(notices(bench)).toMatchObject([{ kind: "notStored", text: "19x", problem: { kind: "number" } }]);
    bench.client.session?.change("0", "1965");
    await bench.settle();
    expect(said(bench)).toEqual([[3, "1965"]]);
  });

  it("does not keep one that could not be sent after another that was", async () => {
    const bench = await started();
    await drawn(bench, 2, 0, [year]);
    bench.client.session?.change("0", "19");
    bench.client.session?.change("0", "19x");
    await stepped(bench, 3, 0);
    await drawn(bench, 4, 1);
    expect(shown(bench)).toEqual([]);
    expect(notices(bench)).toMatchObject([{ text: "19x" }]);
  });

  it("says nothing of a text that the file before has stored", async () => {
    const bench = await started();
    bench.client.session?.change("0", "of a");
    await stepped(bench, 2, 1);
    expect(shown(bench)).toEqual([]);
    expect(notices(bench)).toEqual([]);
  });

  it("is known also from an update that follows a lost one", async () => {
    const bench = await started();
    bench.client.session?.change("0", "of a");
    await stepped(bench, 3, 0);
    bench.tell("s1", { ended: { error: crash() } });
    await bench.pass(500);
    bench.draw("s2");
    await bench.settle();
    expect(shown(bench)).toEqual([]);
    expect(notices(bench)).toMatchObject([{ text: "of a" }]);
  });

  /** The user types into the first file, the plugin draws the next one and crashes before it answers; what the user typed then. */
  async function crashed(typed: { readonly before?: string; readonly after?: string }) {
    const bench = await started();
    if (typed.before !== undefined) bench.client.session?.change("0", typed.before);
    bench.tell("s1", { update: { version: 2, answers: 0, elements: [], calls: [showing(1)] } });
    if (typed.after !== undefined) bench.client.session?.change("0", typed.after);
    await bench.settle();
    bench.tell("s1", { ended: { error: crash() } });
    await bench.pass(500);
    bench.draw("s2");
    await bench.settle();
    return bench;
  }

  it("does not get the text of the file before after a crash; the user reads it", async () => {
    for (const typed of [{ before: "of a" }, { before: "of", after: "of a" }]) {
      const bench = await crashed(typed);
      expect(shown(bench)).toEqual([]);
      expect(bench.client.snapshot().view?.notices).toMatchObject([{ kind: "notStored", text: "of a" }]);
      expect(
        bench.sent.filter(({ session }) => session === "s2").flatMap(({ messages }) => messages),
      ).toEqual([]);
    }
  });

  it("gets its own back", async () => {
    const bench = await crashed({ after: "of b" });
    expect(shown(bench)).toEqual(["of b"]);
    expect(bench.client.snapshot().view?.notices).toEqual([]);
  });

  it("ends a question that was asked about the file before, once", async () => {
    const button: ScreenElement = { type: "button", id: "1", label: "Delete", confirm: "Delete it?" };
    const bench = await started();
    await drawn(bench, 2, 0, [button, { type: "screen", id: "root", children: ["0", "1"] }]);
    const { session } = bench.client;
    if (session === undefined) throw new Error("No session");
    const asked = (seen: number) => isAskedStill({ session, place: { id: "1" }, button, seen }, session);
    expect(asked(2)).toBe(true);
    bench.tell("s1", { update: { version: 3, answers: 0, calls: [showing(1)] } });
    expect([asked(2), asked(3)]).toEqual([false, true]);
    // The plugin says a call again when something was lost.
    bench.tell("s1", { update: { version: 4, answers: 0, calls: [showing(1)] } });
    expect(asked(3)).toBe(true);
  });
});
