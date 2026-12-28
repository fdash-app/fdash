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
