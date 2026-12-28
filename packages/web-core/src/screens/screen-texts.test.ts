import type { ScreenElement, ScreenMessage, ScreenTextAct } from "@fdash-app/contracts";
import { describe, expect, it } from "vitest";
import { started } from "../testing/screen-bench.ts";
import type { TextAnswer } from "./screen-texts.ts";

const news = (place: number) => ({ place, size: 9, encoding: "utf-8" as const });
const LINE: TextAnswer = { result: { line: 3, lines: 5 } };

/** A screen with the view 1 of a text. */
async function opened() {
  const bench = await started();
  const elements: ScreenElement[] = [
    { type: "textView", id: "text", label: "Log", view: 1, source: { from: "own", text: "a" } },
    { type: "textField", id: "find", label: "Find", value: "" },
    { type: "screen", id: "root", children: ["text", "find"] },
  ];
  let version = 2;
  const update = (
    answers: number,
    acts: readonly ScreenTextAct[] = [],
    view = 1,
    changed?: ScreenElement[],
  ) => {
    const calls = acts.map((act, at) => ({ name: "textView" as const, id: version * 1000 + at, view, act }));
    bench.tell("s1", {
      update: {
        version,
        answers,
        ...(version === 2 ? { elements } : changed === undefined ? {} : { elements: changed }),
        ...(calls.length === 0 ? {} : { calls }),
      },
    });
    version += 1;
    return bench.settle();
  };
  await update(0);
  const { session } = bench.client;
  if (session === undefined) throw new Error("not open");
  const said = <T extends ScreenMessage["type"]>(type: T) =>
    bench.said.filter((message): message is Extract<ScreenMessage, { type: T }> => message.type === type);
  return { bench, session, texts: session.texts, update, said };
}

describe("the texts of a screen", () => {
  it("tell the plugin how a view is, the newest once it has heard the one before, and the same only once", async () => {
    const { bench, texts, update, said } = await opened();
    const places = () => said("textView").map((message) => message.news?.place);
    for (const place of [1, 2, 2, 3]) texts.tell(1, { news: news(place) });
    await bench.settle();
    expect(places()).toEqual([1]);
    await update(1);
    expect(places()).toEqual([1, 3]);
    texts.tell(1, { news: news(3), problem: "Gone" });
    await update(2);
    expect(said("textView").at(-1)).toMatchObject({ view: 1, problem: "Gone" });
  });

  it("do what the plugin asks once the view is drawn, in its order", async () => {
    const { bench, texts, update, said } = await opened();
    await update(0, [{ do: "goTo", byte: 4 }, { do: "goToLine", line: 3 }, { do: "findNext" }]);
    const codes = () => said("answer").map(({ call, error }) => [call, error?.code]);
    // Only the line is answered when it is there.
    expect(codes()).toEqual([
      [3000, undefined],
      [3002, undefined],
    ]);
    const done: string[] = [];
    const undrawn = texts.drawn(1, (act) => {
      done.push(act.do);
      return act.do === "goToLine" ? Promise.resolve(LINE) : undefined;
    });
    await bench.settle();
    expect(done).toEqual(["goTo", "goToLine", "findNext"]);
    expect(said("answer").at(-1)).toMatchObject({ call: 3001, result: { line: 3, lines: 5 } });
    undrawn();
    await update(9, [{ do: "goToEnd" }]);
    expect(done).toHaveLength(3);
  });

  it("answer the way to a line of a view that left the screen, which nobody goes any more", async () => {
    const { bench, texts, update, said } = await opened();
    texts.drawn(1, (act) => (act.do === "goToLine" ? new Promise(() => undefined) : undefined));
    await update(0, [{ do: "goToLine", line: 3 }]);
    expect(said("answer")).toEqual([]);
    const next: ScreenElement = {
      type: "textView",
      id: "text",
      label: "Log",
      view: 2,
      source: { from: "own", text: "b" },
    };
    await update(0, [{ do: "goToLine", line: 4 }], 2, [next]);
    await bench.settle();
    expect(said("answer")).toMatchObject([{ call: 3000, error: { code: "CANCELLED" } }]);
    // The same for one that nobody has drawn.
    await update(0, [], 1, [{ ...next, view: 3 }]);
    expect(said("answer")).toMatchObject([{ call: 3000 }, { call: 4000, error: { code: "CANCELLED" } }]);
  });

  it("do what the user wants once the plugin has answered what they did before, and at once else", async () => {
    const { bench, session, texts, update } = await opened();
    const done: string[] = [];
    texts.drawn(1, (act) => void done.push(act.do));
    // What the plugin only hears of the text is nothing the user did.
    texts.tell(1, { news: news(1) });
    session.actInText({ view: 1, do: "goToEnd" }, { id: "next" });
    expect(done).toEqual(["goToEnd"]);
    session.change("find", "a");
    session.change("find", "ab");
    session.actInText({ view: 1, do: "findNext" }, { id: "next" });
    session.change("find", "abc");
    await bench.settle();
    // A key that is held says it again, so nothing of it is kept.
    session.actInText({ view: 1, do: "findPrevious" }, { id: "next", isHeld: true });
    // The news, "a", and "ab", which would have waited for the answer to "a".
    await update(2);
    expect(done).toEqual(["goToEnd"]);
    await update(3);
    expect(done).toEqual(["goToEnd", "findNext"]);
    session.actInText({ view: 2, do: "findNext" }, { id: "next" });
    expect(done).toHaveLength(2);
  });

  it("answer that there is no such view, and that too much waits", async () => {
    const { update, said } = await opened();
    await update(0, [{ do: "goToEnd" }], 2);
    expect(said("answer").at(-1)?.error?.code).toBe("NOT_FOUND");
    const many = Array.from({ length: 100 }, () => ({ do: "findNext" as const }));
    await update(0, many);
    await update(0, [{ do: "findNext" }]);
    const refused = said("answer").filter(({ error }) => error?.code === "VALIDATION_ERROR");
    expect(refused).toHaveLength(1);
  });

  it("do nothing of what the user meant for the file before of a viewer", async () => {
    const { bench, session, texts, update } = await opened();
    const done: string[] = [];
    texts.drawn(1, (act) => void done.push(act.do));
    const step = (answers: number, version: number, id: number) => {
      const path = { rootId: "home", segments: [`${id}.txt`] };
      bench.tell("s1", { update: { version, answers, calls: [{ id, name: "showing", path }] } });
      return bench.settle();
    };
    // Enter after a text that was begun for the file before, which the plugin refuses.
    session.change("find", "of a");
    await step(0, 3, 1);
    session.actInText({ view: 1, do: "findNext" }, { id: "find" });
    // Pressed before the next file showed, and done only after it.
    session.change("find", "of b");
    session.actInText({ view: 1, do: "goToEnd" }, { id: "next" });
    await step(0, 4, 2);
    bench.tell("s1", { update: { version: 5, answers: 9 } });
    await bench.settle();
    expect(done).toEqual([]);
    session.actInText({ view: 1, do: "findPrevious" }, { id: "find" });
    expect(done).toEqual(["findPrevious"]);
    await update(9);
  });
});
