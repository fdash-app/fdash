import { SCREEN_LIMITS, SCREEN_ROOT, type ScreenMessage, type ScreenOpening } from "@fdash-app/contracts";
import { describe, expect, it } from "vitest";
import { definePlugin } from "../define-plugin.ts";
import { errorCodeOf } from "../plugin-error.ts";
import { FakeFiles } from "../testing/fake-files.ts";
import { FakeScreenFiles } from "../testing/fake-screen-files.ts";
import { createPluginHarness } from "../testing/harness.ts";
import { type OpenScreenOptions, openScreen } from "../testing/open-screen.ts";
import { TestSession } from "../testing/test-session.ts";
import { utf8Text } from "../utf8.ts";
import { screen, viewerScreen } from "./define-screen.ts";
import type { ScreenFilesHost } from "./open-files.ts";
import { state } from "./state.ts";
import { ui } from "./ui.ts";
import type { Neighbour } from "./viewer-screen.ts";

const FILES = { "n/a.txt": "one", "n/b.txt": "two", "n/c.txt": "three", "n/d.txt": "four" };
const MANY = Object.fromEntries(
  Array.from({ length: 20 }, (_, at) => [`m/${String(at).padStart(2, "0")}`, ""]),
);

/** Shows its file, where it is, and what it saved about it. */
const notes = viewerScreen(async ({ file, viewer, savedState }) => {
  let shown = file;
  const read = async () => shown.problem?.code ?? utf8Text(await shown.read(0, 100));
  let text = await read();
  const saved = savedState({ line: state(0), marks: state<number[]>([]) });
  const go = async (to: Neighbour | undefined) => {
    if (to === undefined) return;
    shown = await viewer.show(to);
    text = await read();
  };
  return () => {
    const { previous, next, first, last, position, count } = viewer.around();
    return [
      ui.text(`${shown.displayName}: ${text}, ${shown.size} bytes`),
      ui.text(
        `${position ?? "?"} of ${count ?? "?"}, line ${saved.line.get()}, ${saved.marks.get().length} marks`,
      ),
      ui.button("Previous", () => go(previous), { disabled: previous === undefined }),
      ui.button("Next", () => go(next), { disabled: next === undefined }),
      ui.button("First", () => go(first)),
      ui.button("Last", () => go(last)),
      ui.button("Read on", () => {
        saved.line.set(saved.line.get() + 10);
        // Into the list itself, which the next file must not begin with.
        saved.marks.get().push(saved.line.get());
      }),
    ];
  };
});

const harness = (files: Record<string, string> = FILES) =>
  createPluginHarness(definePlugin({ screens: { "t.notes": notes } }), { files });
const opened = (options: OpenScreenOptions = {}) =>
  openScreen(notes, { harness: harness(), file: "n/b.txt", ...options });

describe("the screen of a viewer", () => {
  it("has its file at once and asks fdash nothing for it", async () => {
    const asked: string[] = [];
    const files = new FakeScreenFiles(new FakeFiles("test", FILES, 7, true), true);
    const host: ScreenFilesHost = {
      open: files.open,
      changes: (paths) => files.changes(paths),
      stat: async (path) => {
        asked.push("stat");
        return files.stat(path);
      },
    };
    const plain = viewerScreen(({ file }) => () => [
      ui.text(`${file.displayName} ${file.size} ${file.modifiedAt}`),
    ]);
    const file: ScreenOpening["file"] = {
      path: { rootId: "test", segments: ["n", "a.txt"] },
      size: 3,
      modifiedAt: 7,
    };
    const session = new TestSession(plain, {}, { file }, { files: host });
    await session.pass(30);
    expect(session.updates[0]?.elements).toContainEqual(expect.objectContaining({ text: "a.txt 3 7" }));
    expect(asked).toEqual([]);
  });

  it("needs a file, and another screen gets none", async () => {
    await expect(openScreen(notes, { harness: harness() })).rejects.toThrow("without a file");
    const other = await openScreen(screen((context) => () => [ui.text(`${"file" in context}`)]));
    expect(other.texts).toEqual(["false"]);
  });

  it("steps through the list the user sees, and closes the file before", async () => {
    const view = await opened({ list: ["n/d.txt", "n/b.txt", "n/a.txt"] });
    expect(view.texts.slice(0, 2)).toEqual(["b.txt: two, 3 bytes", "2 of 3, line 0, 0 marks"]);
    await view.press("Next");
    expect(view.texts.slice(0, 2)).toEqual(["a.txt: one, 3 bytes", "3 of 3, line 0, 0 marks"]);
    expect(view.element("button", "Next").disabled).toBe(true);
    await view.press("First");
    expect(view.texts[0]).toBe("d.txt: four, 4 bytes");
    expect(view.element("button", "Previous").disabled).toBe(true);
    const shown = view.calls.flatMap((call) => (call.name === "showing" ? [call.path.segments.at(-1)] : []));
    expect(shown).toEqual(["a.txt", "d.txt"]);
  });

  it("begins with a new state for another file", async () => {
    const view = await opened({ state: { line: 40, marks: [1, 2] } });
    expect(view.texts[1]).toBe("2 of 4, line 40, 2 marks");
    await view.press("Next");
    expect(view.texts[1]).toBe("3 of 4, line 0, 0 marks");
    await view.press("Read on");
    await view.press("Next");
    expect(view.texts[1]).toBe("4 of 4, line 0, 0 marks");
    await view.press("Read on");
    await view.pass(1_000);
    expect(view.state).toEqual({ line: 10, marks: [10] });
  });

  it("hears when the list is another, and the shown file keeps its place when it is gone", async () => {
    const view = await opened();
    await view.changeList(["n/d.txt", "n/c.txt", "n/b.txt", "n/a.txt"]);
    expect(view.texts[1]).toContain("3 of 4");
    await view.changeList(["n/d.txt", "n/c.txt", "n/a.txt"]);
    await view.press("Next");
    expect(view.texts[0]).toContain("a.txt");
    await view.press("Previous");
    expect(view.texts[0]).toContain("c.txt");
  });

  it("goes on to a file that is gone, says why it cannot be read, and goes on from there", async () => {
    const view = await opened({ list: ["n/a.txt", "n/b.txt", "n/c.txt", "n/d.txt"] });
    await view.changeFile("n/c.txt", undefined);
    await view.press("Next");
    expect(view.texts.slice(0, 2)).toEqual(["c.txt: notFound, undefined bytes", "3 of 4, line 0, 0 marks"]);
    expect(view.element("button", "Next").error).toBeUndefined();
    await view.press("Next");
    expect(view.texts[0]).toBe("d.txt: four, 4 bytes");
    const shown = view.calls.flatMap((call) => (call.name === "showing" ? [call.path.segments.at(-1)] : []));
    expect(shown).toEqual(["c.txt", "d.txt"]);
  });

  it("hears when a file that was gone when it was shown is there", async () => {
    const waiting = viewerScreen(({ file, viewer }) => {
      let shown = file;
      return () => [
        ui.text(shown.problem?.code ?? `${shown.size} bytes`),
        ui.button("Next", async () => {
          const { next } = viewer.around();
          if (next === undefined) return;
          shown = await viewer.show(next);
          shown.onChange(() => undefined);
        }),
      ];
    });
    const view = await openScreen(waiting, {
      harness: harness(),
      file: "n/b.txt",
      list: ["n/b.txt", "n/e.txt"],
    });
    await view.press("Next");
    expect(view.texts[0]).toBe("notFound");
    await view.changeFile("n/e.txt", "back");
    expect(view.texts[0]).toBe("4 bytes");
  });

  it("opens with a file that is gone, and goes on from there", async () => {
    const list = ["n/a.txt", "n/gone.txt", "n/c.txt"];
    const view = await opened({ file: "n/gone.txt", list });
    expect(view.texts.slice(0, 2)).toEqual([
      "gone.txt: notFound, undefined bytes",
      "2 of 3, line 0, 0 marks",
    ]);
    await view.press("Next");
    expect(view.texts[0]).toContain("c.txt: three");
  });

  it("refuses a file of another folder at once, and stays", async () => {
    const files = { ...FILES, "o/a.txt": "elsewhere" };
    const lost = viewerScreen(({ file, viewer }) => {
      let shown = file;
      return () => [
        ui.text(`${shown.displayName} ${viewer.around().position}`),
        ui.button("Elsewhere", async () => {
          const path = {
            ...file.path,
            segments: ["o", "a.txt"].map((val) => ({ tag: "text", val }) as const),
          };
          shown = await viewer.show({ path, displayName: "a.txt" });
        }),
      ];
    });
    const view = await openScreen(lost, { harness: harness(files), file: "n/b.txt" });
    await view.press("Elsewhere");
    expect(view.element("button", "Elsewhere").error).toContain("only files of the folder");
    expect(view.texts[0]).toBe("b.txt 2");
    expect(view.calls.filter(({ name }) => name === "showing")).toEqual([]);
  });

  it("knows the files around its own in its first drawing", async () => {
    const plain = viewerScreen(({ viewer }) => () => [ui.text(`${viewer.around().next?.displayName}`)]);
    const path = (name: string) => ({ rootId: "test", segments: ["n", name] });
    const after = [{ path: path("b.txt"), displayName: "b.txt" }];
    const around = { before: [], after, index: 0, count: 2 };
    const session = new TestSession(plain, {}, { file: { path: path("a.txt") }, around });
    await session.pass(30);
    expect(session.updates[0]?.elements).toContainEqual(expect.objectContaining({ text: "b.txt" }));
    // The later ones it has to ask for.
    expect(session.updates[0]?.calls).toMatchObject([{ name: "around" }]);
  });
});

describe("a text that is refused late", () => {
  /** Refuses the title of the first file after `ms`; the user has stepped on by then, and typed `then` there, which is still being stored. */
  const steppedOn = async (ms: number, then?: string) => {
    const checking = viewerScreen(({ viewer, after }) => () => {
      const { next } = viewer.around();
      return [
        ui.button("Next", async () => void (next && (await viewer.show(next)))),
        ui
          .textField("Title")
          .value("")
          .onChange(async (typed) => {
            if (typed === then) await new Promise(() => undefined);
            if (ms > 0) await new Promise<void>((resolve) => after(ms, resolve));
            throw new Error("Too short");
          }),
      ];
    });
    const path = (name: string) => ({ rootId: "test", segments: [name] });
    const after = [{ path: path("b.txt"), displayName: "b.txt" }];
    const around = { before: [], after, index: 0, count: 2 };
    const files = new FakeScreenFiles(new FakeFiles("test", { "a.txt": "", "b.txt": "" }, 0, true), true);
    const session = new TestSession(checking, {}, { file: { path: path("a.txt") }, around }, { files });
    await session.pass(30);
    // The step is done before the refusal is drawn.
    await session.say(
      [
        { type: "change", id: "1", value: "of a" },
        { type: "press", id: "0" },
      ],
      then === undefined ? 500 : 50,
    );
    if (then !== undefined) await session.say([{ type: "change", id: "1", value: then }], 500);
    expect(session.updates.flatMap(({ calls = [] }) => calls)).toContainEqual(
      expect.objectContaining({ name: "showing" }),
    );
    return session.updates.flatMap(({ elements = [] }) => elements);
  };

  it.each([0, 100])("stands above and not in the field of the next file, after %i ms", async (ms) => {
    const elements = await steppedOn(ms);
    expect(elements.filter((one) => one.type === "textField" && one.refused === true)).toEqual([]);
    expect(elements.findLast(({ type }) => type === "banner")).toMatchObject({ text: "Too short" });
  });

  it("is told also when the user has typed into the same field of the next file by then", async () => {
    const elements = await steppedOn(100, "of b");
    expect(elements.filter((one) => one.type === "textField" && one.refused === true)).toEqual([]);
    expect(elements.findLast(({ type }) => type === "banner")).toMatchObject({ text: "Too short" });
  });
});

describe("an error at an element of the file before", () => {
  const failing = viewerScreen(({ file, viewer }) => {
    let shown = file;
    const fail = () => {
      throw new Error("Disk full");
    };
    return () => {
      const { next } = viewer.around();
      return [
        ui.text(shown.displayName),
        ui.button("Next", async () => {
          if (next !== undefined) shown = await viewer.show(next);
        }),
        ui.button("Save", fail),
        ui.textField("Title").value("").onChange(fail),
      ];
    };
  });

  /** What is told of the error in the next file. */
  const told = async (at: "button" | "field", when: "at once" | "unseen" | "seen") => {
    const path = (name: string) => ({ rootId: "test", segments: [name] });
    const after = [{ path: path("b.txt"), displayName: "b.txt" }];
    const around = { before: [], after, index: 0, count: 2 };
    const files = new FakeScreenFiles(new FakeFiles("test", { "a.txt": "", "b.txt": "" }, 0, true), true);
    const session = new TestSession(failing, {}, { file: { path: path("a.txt") }, around }, { files });
    await session.pass(30);
    const seen = session.updates.at(-1)?.version ?? 0;
    const id = at === "button" ? "2" : "3";
    const fails =
      at === "button" ? ({ type: "press", id } as const) : { type: "change" as const, id, value: "x" };
    const next = { type: "press", id: "1" } as const;
    if (when === "at once") await session.say([fails, next], 500);
    else {
      await session.say([fails], 500);
      await session.say([when === "seen" ? next : { ...next, seen }], 500);
    }
    const elements = new Map(
      session.updates.flatMap(({ elements: some = [] }) => some).map((one) => [one.id, one]),
    );
    expect(elements.get("0")).toMatchObject({ text: "b.txt" });
    expect(elements.get(id)).not.toHaveProperty(at === "button" ? "error" : "refused");
    const root = elements.get(SCREEN_ROOT);
    return root?.type === "screen" && root.children.includes("failure") ? elements.get("failure") : undefined;
  };

  it.each(["button", "field"] as const)(
    "goes at the step once the user has seen it at the %s",
    async (at) => {
      expect(await told(at, "seen")).toBeUndefined();
    },
  );

  it.each([
    ["button", "at once"],
    ["button", "unseen"],
    ["field", "at once"],
    ["field", "unseen"],
  ] as const)("of a %s stands above when they stepped before they saw it: %s", async (at, when) => {
    expect(await told(at, when)).toMatchObject({ text: "Disk full" });
  });
});

describe("a save that fails after a newer one of the same field has succeeded", () => {
  /** What stands above the screen once the save of "a" has failed; `then` was done in the field meanwhile. */
  const told = async (then: "ab" | "Enter", steps: boolean) => {
    const saving = viewerScreen(({ viewer, after }) => () => {
      const { next } = viewer.around();
      return [
        ui.button("Next", async () => void (next && (await viewer.show(next)))),
        ui
          .textField("Title", { onSubmit: () => undefined })
          .value("")
          .onChange(async (typed) => {
            if (typed !== "a") return;
            await new Promise<void>((resolve) => after(200, resolve));
            throw new Error("Conflict");
          }),
      ];
    });
    const path = (name: string) => ({ rootId: "test", segments: [name] });
    const after = [{ path: path("b.txt"), displayName: "b.txt" }];
    const around = { before: [], after, index: 0, count: 2 };
    const files = new FakeScreenFiles(new FakeFiles("test", { "a.txt": "", "b.txt": "" }, 0, true), true);
    const session = new TestSession(saving, {}, { file: { path: path("a.txt") }, around }, { files });
    await session.pass(30);
    await session.say([{ type: "change", id: "1", value: "a" }]);
    await session.say([
      then === "Enter" ? { type: "submit", id: "1" } : { type: "change", id: "1", value: then },
    ]);
    if (steps) await session.say([{ type: "press", id: "0" }]);
    await session.pass(500);
    const elements = session.updates.flatMap(({ elements: some = [] }) => some);
    return elements.flatMap((one) => (one.type === "banner" ? [one.text] : []));
  };

  it.each([false, true])("is not told, as only the newer one counts; a step meanwhile: %s", async (steps) => {
    expect(await told("ab", steps)).toEqual([]);
  });

  it.each([false, true])("is told when only Enter came after it; a step meanwhile: %s", async (steps) => {
    expect(await told("Enter", steps)).toEqual(["Conflict"]);
  });
});

/** A session whose files answer when the test says so. */
async function slow() {
  const disk = new FakeFiles("test", MANY, 0, true);
  const files = new FakeScreenFiles(disk, true);
  const waiting: (() => void)[] = [];
  const host: ScreenFilesHost = {
    open: files.open,
    changes: (paths) => files.changes(paths),
    stat: async (path) => {
      await new Promise<void>((resolve) => waiting.push(resolve));
      return files.stat(path);
    },
  };
  const ends: string[] = [];
  const stepping = viewerScreen(({ file, viewer }) => {
    let shown = file;
    const go = async (to: Neighbour | undefined) => {
      if (to === undefined) return;
      try {
        shown = await viewer.show(to);
        ends.push(shown.displayName);
      } catch (error) {
        ends.push(errorCodeOf(error) ?? "?");
        throw error;
      }
    };
    return {
      view: () => [
        ui.text(`${shown.displayName}, ${viewer.around().position ?? "?"}`),
        ui.button("Next", () => go(viewer.around().next)),
        ui.button("Later", async () => {
          await shown.read(0, 1);
          await new Promise(() => undefined);
        }),
      ],
      shortcuts: {
        next: { run: () => go(viewer.around().next), repeats: true },
        previous: () => go(viewer.around().previous),
        last: () => go(viewer.around().last),
        back: () => go({ path: file.path, displayName: file.displayName }),
        read: async () => void (await shown.read(0, 1)),
      },
    };
  });
  const path = (name: string) => ({ rootId: "test", segments: ["m", name] });
  const session = new TestSession(stepping, {}, { file: { path: path("05"), size: 0 } }, { files: host });
  await session.pass(30);
  const neighbour = (at: number) => {
    const displayName = String(at).padStart(2, "0");
    return { path: path(displayName), displayName };
  };
  const near = (from: number, step: number) =>
    Array.from({ length: SCREEN_LIMITS.neighbours }, (_, by) => from + step * (by + 1))
      .filter((at) => at >= 0 && at < 20)
      .map(neighbour);
  const around = (index: number): Omit<Extract<ScreenMessage, { type: "around" }>, "n"> => ({
    type: "around",
    path: path(String(index).padStart(2, "0")),
    before: near(index, -1),
    after: near(index, 1),
    first: neighbour(0),
    last: neighbour(19),
    index,
    count: 20,
  });
  await session.say([around(5)]);
  const text = () => {
    const all = session.updates.flatMap(({ elements = [] }) => elements);
    const last = all.findLast((element) => element.type === "text");
    return last?.type === "text" ? last.text : undefined;
  };
  const says = () =>
    session.updates.flatMap(({ elements = [] }) => elements).filter(({ type }) => type === "banner");
  const key = (name: string, held = false) =>
    session.say([{ type: "shortcut", id: SCREEN_ROOT, name, ...(held ? { held } : {}) }]);
  const answer = async () => {
    for (const go of waiting.splice(0)) go();
    await session.pass(30);
  };
  const remove = (name: string) => disk.remove(`m/${name}`);
  return { session, ends, waiting, around, text, says, key, answer, remove };
}

describe("steps of a viewer that are faster than the disk", () => {
  it("take every press, and show only the last file asked for", async () => {
    const { key, waiting, answer, ends, text, says, session } = await slow();
    for (let press = 0; press < 3; press += 1) await key("next");
    expect(waiting).toHaveLength(3);
    await answer();
    expect(text()).toBe("08, 9");
    expect(ends).toEqual(["cancelled", "cancelled", "08"]);
    expect(says()).toEqual([]);
    const shown = session.updates.flatMap(({ calls = [] }) => calls).filter(({ name }) => name === "showing");
    expect(shown).toHaveLength(1);
  });

  it("leave a button ready for the next press, but not one that works on something else first", async () => {
    const { session, answer, text } = await slow();
    const buttons = () =>
      session.updates.flatMap(({ elements = [] }) => elements).filter((element) => element.type === "button");
    const press = (label: string) => {
      const id = buttons().find((button) => button.label === label)?.id ?? "";
      return session.say([{ type: "press", id }]);
    };
    await press("Next");
    await press("Next");
    expect(buttons().some(({ busy }) => busy === true)).toBe(false);
    await answer();
    expect(text()).toBe("07, 8");
    await press("Later");
    expect(buttons().findLast(({ label }) => label === "Later")?.busy).toBe(true);
  });

  it("count all, however many are made before the first file is open", async () => {
    const { key, answer, text } = await slow();
    for (let press = 0; press < 13; press += 1) await key("next");
    await answer();
    expect(text()).toBe("18, 19");
  });

  it("wait for the file while a key is held, so nothing goes on after it is let go", async () => {
    const { key, answer, text, waiting } = await slow();
    await key("next");
    for (let time = 0; time < 30; time += 1) await key("next", true);
    expect(waiting).toHaveLength(1);
    await answer();
    expect(text()).toBe("06, 7");
    for (let time = 0; time < 30; time += 1) await key("next", true);
    expect(waiting).toHaveLength(1);
    await answer();
    expect(text()).toBe("07, 8");
    expect(waiting).toEqual([]);
  });

  it("go on past a file that is gone", async () => {
    const { key, answer, text, says, remove } = await slow();
    await key("next");
    remove("07");
    await key("next");
    await answer();
    expect(text()).toBe("07, 8");
    expect(says()).toEqual([]);
    await key("next");
    await answer();
    expect(text()).toBe("08, 9");
  });

  it("know the files around still when the shown one is asked for again", async () => {
    const { key, answer, text } = await slow();
    await key("back");
    await key("next");
    await answer();
    expect(text()).toBe("06, 7");
  });

  it("ask for the files around the shown one after a jump that was taken back", async () => {
    const { key, answer, text, session, around } = await slow();
    const asks = () =>
      session.updates.flatMap(({ calls = [] }) => calls).filter(({ name }) => name === "around");
    await key("last");
    await key("back");
    expect(asks()).toHaveLength(2);
    await session.say([around(5)]);
    await key("next");
    await answer();
    expect(text()).toBe("06, 7");
  });

  it("know the next files before fdash has answered", async () => {
    const { key, answer, text, session, around } = await slow();
    for (const place of ["06, 7", "07, 8", "08, 9"]) {
      await key("next");
      await answer();
      expect(text()).toBe(place);
    }
    // What was sent before the last step is about another file.
    await session.say([around(6)]);
    expect(text()).toBe("08, 9");
    await key("previous");
    await answer();
    expect(text()).toBe("07, 8");
  });

  it("go to the last one asked for, and the user is not told of the others", async () => {
    const { key, answer, ends, text, says } = await slow();
    await key("next");
    await key("previous");
    await key("previous");
    await answer();
    expect(text()).toBe("04, 5");
    expect(ends).toEqual(["05", "cancelled", "04"]);
    expect(says()).toEqual([]);
  });

  it("ask again when the user interface lost something", async () => {
    const { session } = await slow();
    const asks = () =>
      session.updates.flatMap(({ calls = [] }) => calls).filter(({ name }) => name === "around");
    expect(asks()).toHaveLength(1);
    await session.say([{ type: "answer", call: asks()[0]?.id ?? 0, result: null }]);
    await session.say([{ type: "repeat" }]);
    expect(asks()).toHaveLength(2);
  });
});
