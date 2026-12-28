import { REMEMBERED_MAX_BYTES, type ScreenCall } from "@fdash-app/contracts";
import { describe, expect, expectTypeOf, it } from "vitest";
import { openScreen } from "../testing/open-screen.ts";
import { TestSession } from "../testing/test-session.ts";
import { type ScreenDefinition, screen } from "./define-screen.ts";
import { type State, state } from "./state.ts";
import { ui } from "./ui.ts";

type Size = "small" | "large";

/** One of each element with a value, all bound. */
const every = screen(({ remembered }) => {
  const look = remembered({
    name: state(""),
    year: state<number | undefined>(1965),
    wrap: state(false),
    size: state<Size>("small"),
    show: state<"all" | "late">("all"),
    width: state(25),
  });
  return () => [
    ui.textField("Name").bind(look.name),
    ui.numberField("Year").bind(look.year),
    ui.checkbox("Wrap").bind(look.wrap),
    ui.select("Size", { small: "Small", large: "Large" }).bind(look.size),
    ui.filter("Show", { all: "All", late: "Late" }).bind(look.show),
    ui.row([ui.column([]), ui.splitter({ label: "Width" }).bind(look.width), ui.column([])]),
  ];
});

async function opened(
  definition: ScreenDefinition,
  remembered?: Record<string, never>,
): Promise<TestSession> {
  const test = new TestSession(definition, {}, remembered === undefined ? {} : { remembered });
  await test.pass(30);
  return test;
}
const callsOf = (test: TestSession): readonly ScreenCall[] => test.updates.flatMap(({ calls = [] }) => calls);

describe("bind", () => {
  it("shows the state of each kind of element and changes it", async () => {
    const test = await openScreen(every);
    expect(test.element("textField", "Year").value).toBe("1965");
    await test.type("Name", "Dune");
    await test.type("Year", "1984");
    await test.type("Wrap", true);
    await test.type("Size", "large");
    await test.type("Show", "late");
    await test.moveSplitter(40);
    const all = { name: "Dune", year: 1984, wrap: true, size: "large", show: "late", width: 40 };
    expect(test.remembered).toEqual(all);
    const again = await openScreen(every, { remembered: test.remembered });
    expect(again.element("textField", "Name").value).toBe("Dune");
    expect(again.element("splitter").value).toBe(40);
  });

  it("does not write what is no number, and tells it at the field", async () => {
    const test = await openScreen(every);
    await test.type("Year", "soon");
    expect(test.element("textField", "Year").error).toBeDefined();
    expect(test.remembered).toEqual({});
  });

  it("runs onChange once the state has the value, and keeps the value when that fails", async () => {
    const seen: unknown[] = [];
    const wrap = state(false);
    const test = await openScreen(
      screen(() => () => [
        ui
          .checkbox("Wrap")
          .bind(wrap)
          .onChange((is) => {
            seen.push([is, wrap.get()]);
            throw new Error("It was not stored");
          }),
      ]),
    );
    await test.type("Wrap", true);
    expect(seen).toEqual([[true, true]]);
    expect(test.element("checkbox", "Wrap")).toMatchObject({ value: true, error: "It was not stored" });
  });

  it("takes a state of the same kind only, and is no part of a screen without a value", () => {
    const size = state<Size>("small");
    expectTypeOf(size).toEqualTypeOf<State<Size>>();
    const field = ui.select("Size", { small: "Small", large: "Large" });
    field.bind(size);
    field.bind(state<Size | undefined>(undefined));
    // @ts-expect-error A choice that the field does not have.
    field.bind(state<Size | "huge">("huge"));
    // @ts-expect-error The field could write one that the state does not take.
    field.bind(state<"small">("small"));
    // A filter may offer only some of what the state can be, and shows nothing chosen where it lacks that one.
    const topic = state<"all" | "late" | "early">("early");
    ui.filter("Show", { all: "All", late: "Late" }).bind(topic);
    ui.filter("Show", { all: "All", late: topic.get() === "all" ? undefined : "Late" }).bind(topic);
    // @ts-expect-error The filter could write one that the state does not take.
    ui.filter("Show", { all: "All", soon: "Soon" }).bind(topic);
    // @ts-expect-error Text into a number.
    ui.textField("Year").bind(state(1965));
    // @ts-expect-error Emptied, it has no number.
    ui.numberField("Year").bind(state(1965));
    ui.numberField("Year", { required: true }).bind(state(1965));
    // @ts-expect-error It has no value yet.
    ui.bar([ui.checkbox("Wrap")]);
    // @ts-expect-error Nobody hears what the user makes of it.
    ui.bar([ui.checkbox("Wrap").value(true)]);
    // Either the state has the value or the plugin decides about it.
    expectTypeOf(ui.checkbox("Wrap").bind(state(true))).not.toHaveProperty("value");
  });
});

describe("a border", () => {
  it("says what its state began with, whatever is remembered or set, and nothing where nobody knows", async () => {
    let width = 40;
    const definition = screen(({ remembered }) => {
      const look = remembered({ width: state(25) });
      const { get, set } = state(30);
      const parts = [
        ui.splitter({ label: "Bound" }).bind(look.width),
        ui
          .splitter({ label: "Heard" })
          .bind(look.width)
          .onChange(() => undefined),
        ui.splitter({ label: "Own" }).bind({ get, set }),
        ui
          .splitter({ label: "Decided" })
          .value(width)
          .onChange((next) => {
            width = next;
          }),
      ];
      return () => [
        ...parts.map((part) => ui.row([ui.column([]), part, ui.column([])])),
        ui.button("Wide", () => look.width.set(70)),
      ];
    });
    const test = await openScreen(definition, { remembered: { width: 60 } });
    const beginnings = () =>
      ["Bound", "Heard", "Own", "Decided"].map((label) => test.element("splitter", label).beginning);
    expect(beginnings()).toEqual([25, 25, undefined, undefined]);
    await test.press("Wide");
    expect(beginnings()).toEqual([25, 25, undefined, undefined]);
  });
});

describe("a filter", () => {
  it("offers only the choices that are there now", async () => {
    let hasLate = false;
    const topic = state<"all" | "late">("late");
    const test = await openScreen(
      screen(() => () => [
        ui.filter("Show", { all: "All", late: hasLate ? "Late" : undefined }).bind(topic),
        ui.button("Load", () => {
          hasLate = true;
        }),
      ]),
    );
    const options = () => test.element("filter", "Show").options.map(({ key }) => key);
    expect([options(), test.element("filter", "Show").value]).toEqual([["all"], "late"]);
    await test.press("Load");
    expect(options()).toEqual(["all", "late"]);
  });
});

describe("remembered", () => {
  const look = (then: (wrap: State<boolean>) => void = () => undefined) =>
    screen(({ remembered }) => {
      const { wrap } = remembered({
        wrap: state(false),
        size: state(14),
        topic: state<string | undefined>(undefined),
      });
      return () => [ui.checkbox("Wrap").bind(wrap), ui.button("Go", () => then(wrap))];
    });

  it("takes what still has the same kind, name by name", async () => {
    const seen: unknown[] = [];
    const definition = screen(({ remembered }) => {
      const all = remembered({
        wrap: state(false),
        size: state(14),
        topic: state<string | undefined>(undefined),
        order: state(["a"]),
      });
      seen.push(...Object.values(all).map(({ get }) => get()));
      return () => [];
    });
    await openScreen(definition, {
      remembered: { wrap: true, size: "large", topic: "space", order: "a", old: 1 },
    });
    expect(seen).toEqual([true, 14, "space", ["a"]]);
  });

  it("goes with the answer to what the user did, only what changed, and not again", async () => {
    const test = await opened(look());
    expect(callsOf(test)).toEqual([]);
    const answered = await test.say([{ type: "change", id: "0", value: true }]);
    expect(answered[0]).toMatchObject({ answers: 1, calls: [{ name: "remember", values: { wrap: true } }] });
    await test.say([{ type: "press", id: "1" }]);
    expect(callsOf(test)).toHaveLength(1);
  });

  it("hears of a value that the plugin changed", async () => {
    const test = await opened(look((wrap) => wrap.set(!wrap.get())));
    await test.say([{ type: "press", id: "1" }]);
    expect(callsOf(test)).toMatchObject([{ name: "remember", values: { wrap: true } }]);
  });

  it("is told when it is too large, until it fits again", async () => {
    const definition = screen(({ remembered }) => {
      const { text } = remembered({ text: state("") });
      return () => [ui.textField("Text").bind(text)];
    });
    const test = await openScreen(definition);
    await test.type("Text", "x".repeat(REMEMBERED_MAX_BYTES));
    expect(test.element("banner").text).toMatch(/remembered of a screen/);
    expect(test.remembered).toEqual({});
    await test.type("Text", "y");
    expect(test.remembered).toEqual({ text: "y" });
    expect(() => test.element("banner")).toThrow();
  });

  it("begins as the author has it where an element cannot show what an older version left", async () => {
    const drawn: unknown[] = [];
    const definition = screen(({ remembered }) => {
      const all = remembered({
        name: state<string | undefined>(undefined),
        size: state<Size>("small"),
        show: state<"all" | "late">("all"),
        width: state(25),
      });
      const name = all.name as State<string>;
      return () => {
        drawn.push(all.size.get());
        return [
          ui.text(`Size ${all.size.get()}`),
          ui.select("Size", { small: "Small", large: "Large" }).bind(all.size),
          ui.filter("Show", { all: "All", late: "Late" }).bind(all.show),
          ui.textField("Name").bind(name),
          ui.row([ui.column([]), ui.splitter({ label: "Width" }).bind(all.width), ui.column([])]),
        ];
      };
    });
    const test = await openScreen(definition, {
      remembered: { name: 5, size: "huge", show: "early", width: 400 },
    });
    expect(test.texts).toContain("Size small");
    expect(test.element("select", "Size").value).toBe("small");
    expect(test.element("filter", "Show").value).toBe("all");
    expect(test.element("splitter").value).toBe(25);
    // Nobody chose that, so what was kept stays until somebody changes it.
    expect(test.calls).toEqual([]);
    await test.moveSplitter(40);
    expect(test.remembered).toEqual({ name: 5, size: "huge", show: "early", width: 40 });
    // What the plugin itself sets wrongly is its error.
    expect(drawn.slice(0, 2)).toEqual(["huge", "small"]);
  });

  it("comes back when a choice that came late is there", async () => {
    const definition = screen(({ remembered }) => {
      const { list } = remembered({ list: state("all") });
      const lists: Record<string, string> = { all: "All" };
      return () => [
        ui.text(`Shows ${list.get()}`),
        ui.select("List", lists).bind(list),
        ui.button("Load", () => {
          lists.mine = "Mine";
        }),
        ui.button("All", () => list.set("all")),
      ];
    });
    const test = await openScreen(definition, { remembered: { list: "mine" } });
    expect(test.texts).toContain("Shows all");
    expect(test.remembered).toEqual({ list: "mine" });
    await test.press("Load");
    expect(test.texts).toContain("Shows mine");
    expect(test.element("select", "List").value).toBe("mine");
    expect(test.remembered).toEqual({ list: "mine" });

    const other = await openScreen(definition, { remembered: { list: "mine" } });
    await other.press("All");
    expect(other.remembered).toEqual({ list: "all" });
    await other.press("Load");
    expect(other.texts).toContain("Shows all");
  });

  it("keeps an emptied value empty", async () => {
    const test = await openScreen(every);
    await test.type("Year", "");
    const again = await openScreen(every, { remembered: test.remembered });
    expect(again.element("textField", "Year").value).toBe("");
  });

  it("refuses at once what JSON would lose", async () => {
    const chosen = (value: unknown) =>
      new TestSession(
        screen(({ remembered }) => {
          remembered({ chosen: state(value) });
          return () => [];
        }),
        {},
        {},
      ).session.failed;
    await expect(chosen(new Set(["a"]))).rejects.toThrow(
      "remembered.chosen has a Set, which fdash cannot keep",
    );
    await expect(chosen({ all: [new Map()] })).rejects.toThrow("a Map");
    await expect(chosen(new Date(0))).rejects.toThrow("a Date");
    await expect(chosen(Number.NaN)).rejects.toThrow("NaN");
  });

  it("tells all its names, so that fdash forgets the others", async () => {
    const test = await openScreen(look(), { remembered: { old: "x".repeat(REMEMBERED_MAX_BYTES - 20) } });
    await test.type("Wrap", true);
    expect(test.remembered).toEqual({ wrap: true });
  });

  it("tells the user why fdash does not take it, and asks again once it is another one", async () => {
    let isFull = true;
    const asked: unknown[] = [];
    const definition = look((wrap) => wrap.set(!wrap.get()));
    const test = await openScreen(definition, {
      onCall: (call) => {
        if (call.name !== "remember") return undefined;
        asked.push(call.values);
        if (isFull) throw new Error("There is no room");
        return undefined;
      },
    });
    await test.press("Go");
    expect(test.element("banner").text).toBe("There is no room");
    expect(asked).toEqual([{ wrap: true }]);
    isFull = false;
    await test.press("Go");
    expect(asked).toEqual([{ wrap: true }, { wrap: false }]);
    expect(test.remembered).toEqual({ wrap: false });
    expect(() => test.element("banner")).toThrow();
  });

  it("sends what was refused again with the next change of another value", async () => {
    const asked: unknown[] = [];
    let whileAsked: string | undefined;
    const definition = screen(({ remembered }) => {
      const { wrap, size } = remembered({ wrap: state(false), size: state(14) });
      return () => [
        ui.button("Wrap", () => wrap.set(true)),
        ui.button("Bigger", () => size.set(size.get() + 1)),
      ];
    });
    const test = await openScreen(definition, {
      onCall: (call) => {
        if (call.name !== "remember") return undefined;
        asked.push(call.values);
        if (asked.length === 1) throw new Error("There is no room");
        whileAsked = test.element("banner").text;
        return undefined;
      },
    });
    await test.press("Wrap");
    await test.press("Bigger");
    expect(asked).toEqual([{ wrap: true }, { wrap: true, size: 15 }]);
    // The reason stood until fdash took it: it does not go and come with each try.
    expect(whileAsked).toBe("There is no room");
    expect(() => test.element("banner")).toThrow();
    expect(test.remembered).toEqual({ wrap: true, size: 15 });
  });

  it("is there once", async () => {
    const twice = screen(({ remembered }) => {
      remembered({ a: state(1) });
      remembered({ b: state(1) });
      return () => [];
    });
    await expect(new TestSession(twice, {}, {}).session.failed).rejects.toThrow("one remembered");
  });
});

describe("focus while the screen opens", () => {
  it("does not hold up the first drawing, and goes with it", async () => {
    const test = await opened(
      screen(async ({ focus }) => {
        await focus("find");
        return () => [ui.textField("Find", { key: "find" }).bind(state(""))];
      }),
    );
    expect(test.updates[0]).toMatchObject({
      version: 1,
      elements: [{ type: "textField", key: "find" }, { type: "screen" }],
      calls: [{ name: "focus", field: "find" }],
    });
  });

  it("finds the key that the author gave in a step", async () => {
    const test = await openScreen(
      screen(({ focus }) => () => [
        ...ui.step("one", [ui.textField("Find", { key: "find" }).bind(state(""))]),
        ui.button("Go", () => focus("find")),
      ]),
    );
    await test.press("Go");
    expect(test.element("button", "Go").error).toBeUndefined();
  });
});
