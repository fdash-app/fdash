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

it("leaves out a filter that has no choice left", async () => {
  const none = () => [
    ui.text("a"),
    ui.bar([ui.filter("Topic", { space: undefined }).value("space").onChange(nothing), ui.text("b")]),
  ];
  const elements = await described(none);
  expect(elements.map(({ type }) => type)).not.toContain("filter");
  expect(one(elements, "1")).toMatchObject({ children: ["1.1"] });
});

it("tells the author once what works but is better otherwise", async () => {
  const many = Object.fromEntries(Array.from({ length: 8 }, (_, at) => [`c${at}`, `Choice ${at}`]));
  const test = await openScreen(
    screen(() => {
      const topic = state("c1");
      const count = state(0);
      return () => [
        ui.filter("Topic", many).bind(topic),
        ui.button("Again", () => count.set(count.get() + 1)),
        ui.column([ui.text(`${count.get()} times`)], { units: 1.3, atLeast: 2.25 }),
      ];
    }),
  );
  await test.press("Again");
  expect(test.log).toEqual([
    expect.stringContaining("The filter 'Topic' has more than 7 choices"),
    expect.stringContaining("`units` is 1.3, and units go in halves, so it counts as 1.5"),
    expect.stringContaining("`atLeast` is 2.25, and units go in halves, so it counts as 2.5"),
  ]);
});

it("refuses sizes that no user interface could draw", async () => {
  await expect(described(() => [ui.column([], { units: 0.5 })])).rejects.toThrow("`units` is 0.5");
  await expect(described(() => [ui.row([], { atLeast: 200.2 })])).rejects.toThrow("`atLeast` is 200.2");
  await expect(described(() => [ui.row([], { units: Number.NaN })])).rejects.toThrow("`units` is NaN");
  await expect(described(() => [ui.column([], { shares: 0 })])).rejects.toThrow("`shares` is 0,");
});

describe("ui.header", () => {
  const rootOf = (elements: readonly ScreenElement[]) => one(elements, "root");

  it("is what the screen writes, stands before nothing, and may come and go", async () => {
    const books = screen(() => {
      const [isShown, year] = [state(true), state("")];
      return () => [
        isShown.get() && ui.header([ui.title("Books"), ui.spacer(), ui.textField("Year").bind(year)]),
        ui.checkbox("Header").bind(isShown),
      ];
    });
    const opened = await openScreen(books);
    const { id } = opened.element("bar");
    expect(opened.element("screen")).toMatchObject({ header: id, children: [expect.not.stringMatching(id)] });
    expect(opened.element("text", "Books")).toMatchObject({ style: "title" });
    await opened.type("Header", false);
    expect(opened.element("screen").header).toBeUndefined();
    expect(opened.texts).not.toContain("Books");
  });

  it("stands once, and in the screen itself", async () => {
    const top = () => ui.header([ui.title("Books")]);
    await expect(described(() => [ui.column([top()])])).rejects.toThrow("stands in the screen itself");
    await expect(described(() => [top(), top()])).rejects.toThrow("A screen has one `ui.header`");
    expect(rootOf(await described(() => []))).not.toHaveProperty("header");
  });
});

describe("ui.menu", () => {
  it("is made on its own and stands in a bar, in the header or by itself", async () => {
    const tools = () =>
      ui.menu(
        [
          ui.button("Find", nothing, { icon: "search", show: "always", open: false }),
          ui.separator(),
          ui.select("Order", { title: "By title" }, { show: "never" }).value("title").onChange(nothing),
          ui.link("Help", "https://example.org", { show: "never" }),
        ],
        { label: "Tools" },
      );
    const elements = await described(() => [ui.header([tools()]), ui.bar([tools()]), tools()]);
    const menus = elements.filter(({ type }) => type === "menu");
    expect(menus).toHaveLength(3);
    for (const menu of menus) expect(menu).toMatchObject({ label: "Tools", children: { length: 4 } });
    const [find] = elements.filter(({ type }) => type === "button");
    expect(find).toMatchObject({ icon: "search", show: "always", open: false });
    for (const hidden of ["select", "link"])
      expect(elements.find(({ type }) => type === hidden)).toMatchObject({ show: "never" });
  });

  it("has a button that opens a part, whose shortcut goes into the part once it is open", async () => {
    const books = screen(() => {
      const isOpen = state(false);
      const words = state("");
      return () => [
        ui.button("Find", () => isOpen.set(!isOpen.get()), { open: isOpen.get(), shortcut: "find" }),
        isOpen.get() && ui.textField("Words", { shortcut: "find" }).bind(words),
      ];
    });
    const opened = await openScreen(books, { shortcuts: [{ id: "find" }] });
    await opened.shortcut("find");
    expect(opened.element("button").open).toBe(true);
    await opened.shortcut("find");
    expect(opened.element("button").open).toBe(true);
    await opened.press("Find");
    expect(opened.element("button").open).toBe(false);
  });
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

describe("what a text means", () => {
  it("says the words of 0.7.0 in those of today, and what is said twice counts once", async () => {
    const elements = await described(() => [
      ui.text("a", { style: "quiet" }),
      ui.text("b", { style: "quiet", tone: "error" }),
      ui.text("c", { style: "strong" }),
      ui.text("d", { style: "status", strong: true }),
      ui.text("e", { strong: false, announce: false }),
    ]);
    const texts = elements.filter(({ type }) => type === "text");
    expect(texts.map(({ id: _id, type: _type, ...said }) => said)).toEqual([
      { text: "a", tone: "quiet" },
      { text: "b", tone: "error" },
      { text: "c", strong: true },
      { text: "d", strong: true, announce: true },
      { text: "e" },
    ]);
  });
});
