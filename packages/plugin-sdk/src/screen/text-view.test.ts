import type { ScreenElementOf, ScreenTextEncoding } from "@fdash-app/contracts";
import { describe, expect, it } from "vitest";
import { encodings, type OpenScreenFile, type State, screen, state, textView, ui } from "../screen.ts";
import { definePlugin, openText } from "../server.ts";
import { createPluginHarness } from "../testing/harness.ts";
import { type OpenedScreen, openScreen } from "../testing/open-screen.ts";
import { TestSession } from "../testing/test-session.ts";

const harness = () =>
  createPluginHarness(definePlugin({}), { files: { "log.txt": "one\ntwo\n", "other.txt": "" } });

/** A screen that shows the file `log.txt`. */
async function shown(options: { readonly follow?: State<boolean> } = {}) {
  const around = harness();
  let file: OpenScreenFile | undefined;
  const log = screen(async ({ openFile, focus }) => {
    file = await openFile(around.path("log.txt"));
    const text = openText(file);
    const view = textView(text);
    return () => [
      ui.textView(view, { label: "Log", key: "log", ...options }),
      ui.text(`${text.encoding} ${text.size} ${text.isBinary} ${text.hasBroken} ${text.isSmall}`),
      ui.text(`${view.place} ${view.problem}`),
      ui.text(`${view.counting?.percent} %`),
      ui.button("Close", () => file?.close()),
      ui.button("Go", async () => {
        await focus("log");
        await view.goToLine(7);
      }),
    ];
  });
  return openScreen(log, { harness: around });
}

const elementOf = (test: OpenedScreen): ScreenElementOf<"textView"> => test.element("textView");

describe("a view of a file", () => {
  it("names the file, which the user interface reads by itself, until the plugin closes it", async () => {
    const test = await shown({ follow: state(true) });
    expect(elementOf(test)).toMatchObject({ view: 1, key: "log", follow: true });
    const source = { from: "file", path: { rootId: "test", segments: ["log.txt"] } };
    expect(elementOf(test).source).toEqual(source);
    await test.press("Close");
    expect(elementOf(test).source).toEqual({ ...source, closed: true });
  });

  it("tells what it finds out about the text, and why it cannot be read", async () => {
    const test = await shown();
    expect(test.texts).toContain("undefined 8 false false false");
    expect(test.texts).toContain("undefined undefined");
    await test.seeText({ place: 4, size: 12, encoding: "windows-1252", hasBroken: true, isSmall: true });
    expect(test.texts).toContain("windows-1252 12 false true true");
    await test.seeText({ place: 4, isBinary: true, problem: "Gone" });
    expect(test.texts).toContain("utf-8 0 true false false");
    expect(test.texts).toContain("4 Gone");
  });

  it("names the encoding of the plugin, and the lines are read in the one that the user chose", async () => {
    const around = createPluginHarness(definePlugin({}), {
      files: { "log.txt": Uint8Array.of(0x61, 0, 0x62, 0) },
    });
    const log = screen(async ({ openFile }) => {
      const text = openText(await openFile(around.path("log.txt")), { encoding: "utf-16le" });
      const view = textView(text);
      let lines = "";
      return () => [
        ui.textView(view, { label: "Log" }),
        ui.text(`Lines: ${lines}`),
        ui.button("Read", async () => {
          lines = "";
          for await (const line of text.lines()) lines += line.text;
        }),
      ];
    });
    const test = await openScreen(log, { harness: around });
    expect(elementOf(test).source).toMatchObject({ encoding: "utf-16le" });
    await test.press("Read");
    expect(test.texts).toContain("Lines: ab");
    await test.seeText({ encoding: "utf-16be", hasChosenEncoding: true });
    await test.press("Read");
    expect(test.texts).toContain("Lines: \u6100\u6200");
    // The user chose that the bytes tell it.
    await test.seeText({ encoding: "utf-8" });
    await test.press("Read");
    expect(test.texts).toContain("Lines: a\0b\0");
  });

  it("is read in the encoding that the user chooses in the screen, and says when the one of fdash is a guess", async () => {
    const around = harness();
    const log = screen(async ({ openFile }) => {
      const text = openText(await openFile(around.path("log.txt")));
      const view = textView(text);
      const encoding = state<ScreenTextEncoding>("automatic");
      return () => [
        ui.header([ui.menu([ui.select("Encoding", encodings(), { show: "never" }).bind(encoding)])]),
        ui.textView(view, { label: "Log", encoding }),
        ui.text(`guessed: ${text.isEncodingGuessed}`),
      ];
    });
    const test = await openScreen(log, { harness: around });
    expect(elementOf(test).encoding).toBe("automatic");
    expect(test.element("select").options.slice(0, 2)).toEqual([
      { key: "automatic", label: "Automatic" },
      { key: "utf-8", label: "UTF-8" },
    ]);
    await test.seeText({ encoding: "windows-1250", hasGuessedEncoding: true });
    expect(test.texts).toContain("guessed: true");
    await test.type("Encoding", "windows-1252");
    expect(elementOf(test).encoding).toBe("windows-1252");
    await test.seeText({ encoding: "windows-1252", hasChosenEncoding: true });
    expect(test.texts).toContain("guessed: false");
  });

  it("says where the user is in it at any place of the screen", async () => {
    const places = screen(() => {
      const [first, second] = [textView(openText("a")), textView(openText("b"))];
      return () => [
        ui.bar([ui.textPlace(second)]),
        ui.textView(first, { label: "A" }),
        ui.textView(second, { label: "B" }),
      ];
    });
    const test = await openScreen(places);
    const { view } = test.element("textPlace");
    expect(test.element("textView", "B").view).toBe(view);
    expect(test.element("textView", "A").view).not.toBe(view);
  });

  it("tells how far the counting of lines is", async () => {
    const test = await shown();
    await test.seeText({ place: 0, counting: { percent: 40 } });
    expect(test.texts).toContain("40 %");
  });

  it("lets a button and Enter do without the plugin what needs no choice", async () => {
    const heard: string[] = [];
    const finder = screen(() => {
      const view = textView(openText("a"));
      const find = state("");
      return () => [
        ui.textField("Find", { onSubmit: view.findNext }).bind(find),
        ui.button("Next", view.findNext),
        ui.button("Back", () => {
          heard.push("Back");
          view.findPrevious();
        }),
        ui.textView(view, { label: "A", search: { text: find } }),
      ];
    });
    const test = await openScreen(finder);
    const act = { view: 1, do: "findNext" };
    expect(test.element("button", "Next")).toMatchObject({ act });
    expect(test.element("textField", "Find")).toMatchObject({ act });
    expect(test.element("textField", "Find")).not.toHaveProperty("submits");
    expect(test.element("button", "Back")).not.toHaveProperty("act");
    await test.press("Back");
    expect(heard).toEqual(["Back"]);
    await test.press("Next");
    await test.submit("Find");
    const acts = test.calls.map((call) => call.name === "textView" && call.act.do);
    expect(acts).toEqual(["findPrevious", "findNext", "findNext"]);
  });

  it("takes the focus by its key, and answers when a line is there", async () => {
    const test = await shown();
    await test.press("Go");
    expect(test.calls).toMatchObject([
      { name: "focus", field: "log" },
      { name: "textView", view: 1, act: { do: "goToLine", line: 7 } },
    ]);
    expect(test.element("button", "Go")).not.toHaveProperty("busy");
  });

  it("does everything that waited while the view was hidden once it is back, in its order", async () => {
    const isShown = state(true);
    const test = await openScreen(
      screen(() => {
        const view = textView(openText("one\ntwo\n"));
        return () => [
          ui.checkbox("Text").bind(isShown),
          isShown.get() && ui.textView(view, { label: "Log" }),
          ui.button("Go", () => {
            view.goTo(4);
            view.select({ from: 4, to: 7 });
            view.findNext();
          }),
        ];
      }),
    );
    const acts = () => test.calls.flatMap((call) => (call.name === "textView" ? [call.act.do] : []));
    await test.type("Text", false);
    await test.press("Go");
    await test.press("Go");
    expect(acts()).toEqual([]);
    await test.type("Text", true);
    expect(acts()).toEqual(["goTo", "select", "findNext", "goTo", "select", "findNext"]);
  });

  it("shows a state that has nothing a view can show as it begins", async () => {
    const wraps = screen(({ remembered }) => {
      const { wrap } = remembered({ wrap: state(true) });
      const view = textView(openText("a"));
      return () => [ui.textView(view, { label: "A", wrap }), ui.text(String(wrap.get()))];
    });
    const test = await openScreen(wraps, { remembered: { wrap: false } });
    expect(elementOf(test)).not.toHaveProperty("wrap");
    expect(test.texts).toContain("false");
  });
});

describe("an own text", () => {
  it("is read by lines as a file is, and becomes another", async () => {
    const text = openText("one\r\ntwo\n");
    const lines = async () => {
      const all: string[] = [];
      for await (const line of text.lines()) all.push(line.text);
      return all;
    };
    expect(await lines()).toEqual(["one", "two"]);
    text.set("é");
    expect(await lines()).toEqual(["é"]);
    expect([text.size, text.encoding]).toEqual([2, "utf-8"]);
  });

  it("has a limit", () => {
    expect(() => openText("é".repeat(128 * 1024))).not.toThrow();
    expect(() => openText("é".repeat(128 * 1024 + 1))).toThrow("at most 256 KiB");
    expect(() => openText("").set("a".repeat(256 * 1024 + 1))).toThrow(RangeError);
  });
});

it("says from which length on a line is broken", async () => {
  const length = state(16 * 1024);
  const view = textView(openText("a"));
  const test = await openScreen(
    screen(() => () => [
      ui.textView(view, { label: "A", breakLinesAfter: length }),
      ui.button("Shorter", () => length.set(1024)),
    ]),
  );
  expect(elementOf(test).breakLinesAfter).toBe(16 * 1024);
  await test.press("Shorter");
  expect(elementOf(test).breakLinesAfter).toBe(1024);
});

describe("mistakes of the author", () => {
  const failure = async (view: () => ReturnType<typeof ui.textView>[]) =>
    new TestSession(
      screen(() => view),
      {},
      {},
    ).session.failed.catch((error: unknown) => String(error));

  it("one view in two places", async () => {
    const view = textView(openText("a"));
    const twice = () => [ui.textView(view, { label: "A" }), ui.textView(view, { label: "B" })];
    expect(await failure(twice)).toContain("A view of a text stands in one place");
  });

  it("a view made while the screen is drawn, which would be another one each time", async () => {
    const each = () => [ui.textView(textView(openText("a")), { label: "A" })];
    expect(await failure(each)).toContain("Make a view of a text where the states are made");
  });

  it("numbers that are none of a place, before fdash sees them", async () => {
    const view = textView(openText("a"));
    expect(() => view.goTo(-1)).toThrow("A byte is a whole number from 0 on, not -1");
    expect(() => view.findMatch(0.5)).toThrow(RangeError);
    expect(() => view.select({ from: 0, to: Number.NaN })).toThrow(RangeError);
    await expect(view.goToLine(0)).rejects.toThrow("A line is a whole number from 1 on, not 0");
  });

  it("a length of lines that fdash does not take", async () => {
    const view = textView(openText("a"));
    const of = (breakLinesAfter: number) =>
      failure(() => [ui.textView(view, { label: "A", breakLinesAfter })]);
    const why = "`breakLinesAfter` is a whole number from 1024 to 16384";
    expect(await of(1000)).toContain(`${why}, not 1000`);
    expect(await of(100_000)).toContain(`${why}, not 100000`);
  });

  it("the text of a file that only a task has", async () => {
    let told: unknown;
    const task = createPluginHarness(
      definePlugin({
        tasks: {
          async read(_input, t) {
            const path = task.path("a.txt");
            const text = openText(t.files.open(path, await t.files.stat(path)));
            try {
              textView(text);
            } catch (error) {
              told = error;
            }
            return {};
          },
        },
      }),
      { files: { "a.txt": "a" } },
    );
    await task.task("read", null);
    expect(told).toMatchObject({ code: "invalidInput" });
  });
});
