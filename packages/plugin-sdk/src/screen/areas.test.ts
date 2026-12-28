import type { ScreenElement } from "@fdash-app/contracts";
import { describe, expect, it } from "vitest";
import { openScreen } from "../testing/open-screen.ts";
import { TestSession } from "../testing/test-session.ts";
import { screen } from "./define-screen.ts";
import type { Parts } from "./part.ts";
import { shelf } from "./samples/shelf.ts";
import { state } from "./state.ts";
import { ui } from "./ui.ts";

async function described(view: () => Parts): Promise<readonly ScreenElement[]> {
  const test = new TestSession(
    screen(() => view),
    {},
    {},
  );
  await test.pass(30);
  await Promise.race([test.session.failed, Promise.resolve()]);
  return test.updates.flatMap(({ elements = [] }) => elements);
}
const nothing = () => undefined;
const one = (elements: readonly ScreenElement[], id: string) => elements.find((element) => element.id === id);

describe("ui.byRoom", () => {
  it("knows a part by its key in both arrangements, wherever it stands in them", async () => {
    const field = () => ui.textField("Name", { key: "name" }).value("").onChange(nothing);
    const elements = await described(() => [
      ui.byRoom({ wide: [ui.bar([field(), ui.text("wide")])], narrow: [ui.text("narrow"), field()] }),
    ]);
    expect(one(elements, "0")).toMatchObject({ wide: ["0.wide.0"], narrow: ["0.narrow.0", "0.:name"] });
    expect(one(elements, "0.wide.0")).toMatchObject({ children: ["0.:name", "0.wide.0.1"] });
    expect(elements.filter(({ type }) => type === "textField")).toMatchObject([{ keyed: true, key: "name" }]);
  });

  it("knows a part that was made once, with all that is in it", async () => {
    const list = ui.column([ui.text("in it"), ui.button("Go", nothing)]);
    const elements = await described(() => [ui.byRoom({ wide: [ui.text("a"), list], narrow: [list] })]);
    expect(one(elements, "0")).toMatchObject({ wide: ["0.wide.0", "0.wide.1"], narrow: ["0.wide.1"] });
    expect(elements.filter(({ type }) => type === "button")).toHaveLength(1);
  });

  it("goes into another one", async () => {
    const text = ui.text("a");
    const inner = () => ui.byRoom({ wide: [text], narrow: [text] });
    const elements = await described(() => [ui.byRoom({ wide: [inner()], narrow: [inner(), text] })]);
    // The last one stands beside another arrangement with the same part, so it is another one.
    expect(one(elements, "0")).toMatchObject({ narrow: ["0.narrow.0", "0.narrow.1"] });
    expect(one(elements, "0.narrow.0")).toMatchObject({ wide: ["0.wide.0.wide.0"] });
  });

  it.each<{ what: string; wide: Parts; narrow: Parts; problem: string }>([
    {
      what: "described in two ways",
      wide: [ui.text("a", { key: "k" })],
      narrow: [ui.text("b", { key: "k" })],
      problem: "stands in both arrangements of ui.byRoom, but not alike",
    },
    {
      what: "of another type",
      wide: [ui.text("a", { key: "k" })],
      narrow: [ui.button("a", nothing, { key: "k" })],
      problem: "but not alike",
    },
    {
      what: "twice in one",
      wide: [ui.text("a", { key: "k" }), ui.column([ui.text("a", { key: "k" })])],
      narrow: [],
      problem: "Two parts of one arrangement in ui.byRoom have the key 'k'",
    },
  ])("refuses a key that is $what", async ({ wide, narrow, problem }) => {
    await expect(described(() => [ui.byRoom({ wide, narrow })])).rejects.toThrow(problem);
  });
});

it("refuses a filter that has no choice left", async () => {
  const none = () => [ui.filter("Topic", { space: undefined }).value("space").onChange(nothing)];
  await expect(described(none)).rejects.toThrow("The filter 'Topic' has no choices");
});

it("refuses sizes that no user interface could draw", async () => {
  await expect(described(() => [ui.column([], { units: 0.5 })])).rejects.toThrow("`units` is 0.5");
  await expect(described(() => [ui.row([], { atLeast: 1.3 })])).rejects.toThrow("`atLeast` is 1.3");
  await expect(described(() => [ui.column([], { shares: 0 })])).rejects.toThrow("`shares` is 0,");
});

describe("ui.splitter", () => {
  it("is the user's and fdash's alone without a handler", async () => {
    const elements = await described(() => [ui.column([]), ui.splitter(), ui.column([])]);
    expect(one(elements, "1")).toEqual({ type: "splitter", id: "1" });
  });

  it("has a value as a field does when the plugin keeps its place, which may put it back", async () => {
    const halves = screen(() => {
      const left = state(25);
      return () => [
        ui.row([ui.column([ui.text(`${left.get()} percent`)]), ui.splitter().bind(left), ui.column([])]),
        ui.button("Back", () => {
          left.set(25);
        }),
      ];
    });
    const opened = await openScreen(halves);
    await opened.moveSplitter(38.5);
    expect(opened.texts).toContain("38.5 percent");
    expect(opened.element("splitter")).toMatchObject({ value: 38.5 });
    await opened.press("Back");
    expect(opened.texts).toContain("25 percent");
    expect(() => opened.moveSplitter(50, "Width")).toThrow("a splitter 'Width' with `onChange`");
  });

  it("takes a percentage only", async () => {
    const view = () => [ui.column([]), ui.splitter().value(0.4).onChange(nothing), ui.column([])];
    await expect(described(view)).rejects.toThrow("a percentage from 1 to 99, not 0.4");
  });

  it("keeps its name while the parts beside it come and go, so its place is found again", async () => {
    let isOpen = false;
    const view = () => [
      ui.row([
        isOpen && ui.column([], { units: 8 }),
        isOpen && ui.splitter(),
        ui.column([]),
        ui.splitter(),
        ui.column([]),
      ]),
    ];
    const closed = await described(view);
    isOpen = true;
    const opened = await described(view);
    expect(one(closed, "0")).toMatchObject({ children: ["0.2", "0.3", "0.4"] });
    expect(one(opened, "0")).toMatchObject({ children: ["0.0", "0.1", "0.2", "0.3", "0.4"] });
  });
});

describe("openScreen", () => {
  it("shows the arrangement that the test asks for, in which the same field takes the text", async () => {
    for (const room of ["wide", "narrow"] as const) {
      const opened = await openScreen(shelf, { room });
      await opened.type("Search", "ul");
      expect(opened.rows("Books").map(({ key }) => key)).toEqual(["ulysses"]);
      expect(opened.texts.filter((text) => text === "Search")).toHaveLength(1);
    }
  });

  it("closes what is in front, or what has the title", async () => {
    const opened = await openScreen(shelf);
    await opened.press("Lend");
    await opened.open("emma");
    await opened.dismiss("Lend a book");
    expect(() => opened.element("panel")).toThrow("The screen has not a panel");
    expect(opened.element("details", "Emma").open).toBe(true);
    await opened.dismiss();
    expect(opened.element("details", "Emma").open).toBeUndefined();
  });
});
