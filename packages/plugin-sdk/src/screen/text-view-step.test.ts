import type { ScreenCall, ScreenElement, ScreenOpening, ScreenTextNews } from "@fdash-app/contracts";
import { describe, expect, it } from "vitest";
import { FakeFiles } from "../testing/fake-files.ts";
import { FakeScreenFiles } from "../testing/fake-screen-files.ts";
import { type Said, TestSession } from "../testing/test-session.ts";
import { openText } from "../text.ts";
import { viewerScreen } from "./define-screen.ts";
import { textView } from "./text-view.ts";
import { ui } from "./ui.ts";

const path = (name: string) => ({ rootId: "test", segments: ["n", name] });

/** A viewer whose every file has a view of its own. */
const reader = viewerScreen(({ file, viewer }) => {
  let shown = file;
  let text = openText(file);
  let view = textView(text);
  const first = view;
  let said = "nothing";
  return () => {
    const { next } = viewer.around();
    const { place, line, search } = view;
    return [
      ui.button("Next", async () => {
        if (next === undefined) return;
        shown = await viewer.show(next);
        text = openText(shown);
        view = textView(text);
        said = "nothing";
      }),
      ui.button("Go in the first", async () => {
        const there = await first.goToLine(3);
        said = `line ${there.line}`;
      }),
      ui.button("Go", async () => {
        const there = await view.goToLine(70);
        said = `line ${there.line} of ${there.lines}`;
      }),
      ui.button("Next match", view.findNext),
      ui.text(`${shown.displayName}: ${JSON.stringify([place, line, search])}, ${text.isSmall}, ${said}`),
      ui.textView(view, { label: "Text", search: { text: "a" } }),
      ui.textPlace(view),
    ];
  };
});

const NEWS: ScreenTextNews = {
  place: 40,
  line: 7,
  size: 900,
  encoding: "utf-8",
  isSmall: true,
  search: { state: "found", number: 1, count: 3 },
};
const NOTHING = "b.txt: [null,null,null], false, nothing";

async function opened() {
  const files = new FakeScreenFiles(new FakeFiles("test", { "n/a.txt": "a", "n/b.txt": "b" }, 7, true), true);
  let letGo: (() => void) | undefined;
  const held = { isHeld: false };
  const file: ScreenOpening["file"] = { path: path("a.txt"), size: 1, modifiedAt: 7 };
  const around: ScreenOpening["around"] = {
    before: [],
    after: [{ path: path("b.txt"), displayName: "b.txt" }],
    index: 0,
    count: 2,
  };
  const session = new TestSession(
    reader,
    {},
    { file, around },
    {
      files: {
        open: files.open,
        changes: (paths) => files.changes(paths),
        stat: async (at) => {
          if (held.isHeld)
            await new Promise<void>((resolve) => {
              letGo = resolve;
            });
          return files.stat(at);
        },
      },
    },
  );
  await session.pass(30);
  const all = () => {
    const elements = new Map<string, ScreenElement>();
    for (const { elements: some = [] } of session.updates) for (const one of some) elements.set(one.id, one);
    return [...elements.values()];
  };
  const button = (label: string) => all().find((one) => one.type === "button" && one.label === label);
  const calls = (): ScreenCall[] => session.updates.flatMap(({ calls = [] }) => calls);
  const press = (label: string): Said => ({ type: "press", id: button(label)?.id ?? "" });
  return {
    session,
    held,
    letGo: () => letGo?.(),
    all,
    button,
    press,
    /** The number of the call for the line. */
    line: () => calls().findLast((call) => call.name === "textView")?.id ?? 0,
    said: () => all().flatMap((one) => (one.type === "text" ? [one.text] : [])),
  };
}

describe("a viewer with a view of a text goes to the next file", () => {
  it("and nothing of the file before is said of the new one, whatever is on its way", async () => {
    const { session, press, line, said, all, button } = await opened();
    await session.say([{ type: "textView", view: 1, news: NEWS }]);
    expect(said()).toEqual(['a.txt: [40,7,{"state":"found","number":1,"count":3}], true, nothing']);
    await session.say([press("Go")]);
    const call = line();
    expect(button("Go")).toMatchObject({ busy: true });
    await session.say([press("Next")]);
    expect(said()).toEqual([NOTHING]);
    // The way to a line of the file before keeps no button busy, and nobody hears that it ended.
    expect(button("Go")).not.toHaveProperty("busy");
    expect(button("Go")).not.toHaveProperty("error");
    const view = all().find((one) => one.type === "textView");
    expect(view).toMatchObject({ view: 2, source: { path: path("b.txt") } });
    expect(all().find((one) => one.type === "textPlace")).toMatchObject({ view: 2 });
    expect(button("Next match")).toMatchObject({ act: { view: 2 } });

    // Now what was on its way: matches, the place, the total of lines, and why the text was not read any more.
    const late: ScreenTextNews = { ...NEWS, place: 80, search: { state: "found", number: 2, count: 9 } };
    await session.say([
      { type: "textView", view: 1, news: late, problem: "Gone" },
      { type: "answer", call, result: { line: 70, lines: 900 } },
    ]);
    expect(said()).toEqual([NOTHING]);
    await session.say([{ type: "textView", view: 2, news: { ...NEWS, place: 0 } }]);
    expect(said()[0]).toContain("b.txt: [0,7,");
    expect(session.log).toEqual([]);
  });

  it("also when the way to a line begins or ends while the next file is opened", async () => {
    for (const answer of [
      { result: { line: 70, lines: 900 } },
      { error: { code: "CANCELLED", message: "The view went elsewhere" } },
      { error: { code: "IO_ERROR", message: "It cannot be read" } },
    ] as const) {
      const { session, held, letGo, press, line, said, all, button } = await opened();
      held.isHeld = true;
      await session.say([press("Next"), press("Go")]);
      const call = line();
      letGo();
      await session.say([{ type: "answer", call, ...answer }]);
      expect(said()).toEqual([NOTHING]);
      expect(button("Go")).not.toHaveProperty("busy");
      expect(button("Go")).not.toHaveProperty("error");
      // Why a line could not be read is told where it does not seem to be about the next file.
      const above = all().find((one) => one.id === "failure");
      const isFailure = "error" in answer && answer.error.code === "IO_ERROR";
      expect(above).toEqual(isFailure ? expect.objectContaining({ text: "It cannot be read" }) : undefined);
    }
  });

  it("and a way to a line of a view that is not shown any more ends at once", async () => {
    const { session, press, said, button } = await opened();
    await session.say([press("Next")]);
    await session.say([press("Go in the first")]);
    expect(button("Go in the first")).not.toHaveProperty("busy");
    expect(button("Go in the first")).not.toHaveProperty("error");
    expect(said()).toEqual([NOTHING]);
  });

  it("while a user who goes elsewhere is told nothing, but why a line cannot be read", async () => {
    for (const code of ["CANCELLED", "IO_ERROR"] as const) {
      const { session, press, line, button } = await opened();
      await session.say([press("Go")]);
      await session.say([{ type: "answer", call: line(), error: { code, message: "Not there" } }]);
      expect(button("Go")).not.toHaveProperty("busy");
      expect((button("Go") as { readonly error?: string }).error).toBe(
        code === "CANCELLED" ? undefined : "Not there",
      );
    }
  });

  it("also with a way to a line that fdash has not heard of", async () => {
    const { session, held, letGo, press, said, button } = await opened();
    held.isHeld = true;
    await session.say([press("Next")]);
    letGo();
    await session.say([press("Go")]);
    expect(said()).toEqual([NOTHING]);
    // It was for the file before, or it is on its way in the new one: it never waits for the old one.
    const calls = session.updates.flatMap(({ calls = [] }) =>
      calls.filter(({ name }) => name === "textView"),
    );
    const isBusy = (button("Go") as { readonly busy?: boolean }).busy === true;
    expect(isBusy).toBe(calls.some((call) => call.name === "textView" && call.view === 2));
  });
});
