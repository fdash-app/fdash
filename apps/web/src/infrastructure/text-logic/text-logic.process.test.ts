// The built modules of the text logic against the contract, through the same calls as the app makes: that of a text to read and that
// of an editable one. A field that has another name on one side fails here, and so does a text without words. One file, so that they are built once.
import { execFileSync } from "node:child_process";
import { readFileSync } from "node:fs";
import { fileURLToPath } from "node:url";
import {
  type TextArrivalDto,
  type TextEditedDto,
  TextEditedSchema,
  TextEncodingSchema,
  TextKeyDoneSchema,
  type TextSaidDto,
  type TextSpanDto,
  type TextToldDto,
  type TextViewDto,
  TextViewSchema,
} from "@fdash-app/contracts";
import { beforeAll, describe, expect, it, vi } from "vitest";
import CASES from "../../../../../rust/vectors/text-edit.json" with { type: "json" };
import { SAID_IN_TEXTS } from "../../i18n/said-in-texts.ts";
import { OwnTextSource } from "./own-text-source.ts";
import type { TextEditLogic, TextToEdit } from "./text-edit-logic.ts";
import type { TextLogic } from "./text-logic.ts";

const REPOSITORY = fileURLToPath(new URL("../../../../../", import.meta.url));
const NUMBERED = Array.from({ length: 30_000 }, (_, line) => `line ${line + 1}\n`).join("");
const WORDS: Readonly<Record<string, string>> = SAID_IN_TEXTS;

let start: () => TextLogic;
let startEdit: () => TextEditLogic;

beforeAll(async () => {
  execFileSync(process.execPath, ["tooling/rust/build-text-logic.mjs"], {
    cwd: REPOSITORY,
    stdio: "inherit",
  });
  // After the build, which makes the files they name.
  const { TextLogic } = await import("./text-logic.ts");
  const { TextEditLogic } = await import("./text-edit-logic.ts");
  const code = (name: string) =>
    new WebAssembly.Module(readFileSync(new URL(`./${name}.wasm`, import.meta.url)));
  const [toRead, toEdit] = [code("text-logic"), code("text-edit-logic")];
  start = () => new TextLogic(new WebAssembly.Instance(toRead));
  startEdit = () => new TextEditLogic(new WebAssembly.Instance(toEdit));
}, 300_000);

const saidIn = ({ frame }: TextViewDto): TextSaidDto[] =>
  [...frame.place, frame.note?.said, frame.bar?.label].filter((said) => said !== undefined && said !== null);

/** A text of the app: its questions are answered from bytes in memory, except the scans. */
class Opened {
  readonly logic = start();
  readonly said: string[] = [];
  readonly asked: string[] = [];
  readonly arrivals: TextArrivalDto[] = [];
  readonly #content: Uint8Array;
  view: TextViewDto;
  /** Where it scrolled last. */
  wentTo: TextViewDto["show"] = null;

  constructor(content: string, byte = 0) {
    this.#content = new TextEncoder().encode(content);
    const options = { wordWrap: true, lineNumbers: true };
    this.logic.tell({ tell: "open", path: "~work/a b.txt", byte, options, encoding: null });
    this.view = this.settle();
  }

  settle(): TextViewDto {
    for (;;) {
      const { view, now } = this.logic.settle();
      // Nothing is there that the contract does not know, and nothing is missing.
      expect(TextViewSchema.parse(view)).toEqual(view);
      for (const said of saidIn(view)) this.#hear(said);
      this.view = view;
      if (view.arrival !== null) this.arrivals.push(view.arrival);
      this.wentTo = view.show ?? this.wentTo;
      for (const ask of view.asks) this.#answer(ask);
      if (view.asks.length === 0 && (view.wake === null || view.wake > now)) return view;
    }
  }

  #hear({ key, values }: TextSaidDto): void {
    const wanted = [...(WORDS[key] ?? "").matchAll(/\{\{(\w+)\}\}/g)].map(([, name]) => name);
    expect(Object.keys(values).sort(), key).toEqual([...new Set(wanted)].sort());
    this.said.push(key);
  }

  #answer(ask: TextViewDto["asks"][number]): void {
    this.asked.push(ask.ask);
    if (ask.ask === "token") this.logic.tell({ tell: "token", token: "secret", seconds: 60 });
    if (ask.ask !== "read") return;
    const { id, range } = ask;
    const [, from, to] = /^bytes=(\d+)-(\d+)$/.exec(range ?? "") ?? [];
    if (from === undefined || to === undefined) {
      expect(ask.query).toMatchObject({ token: "secret" });
      this.logic.tell({ tell: "notAnswered", id, message: "No scans here" });
      return;
    }
    expect(ask.query).toEqual({ path: "~work/a b.txt" });
    const bytes = this.#content.subarray(Number(from), Number(to) + 1);
    const contentRange = `bytes ${from}-${Number(from) + bytes.length - 1}/${this.#content.length}`;
    this.logic.tell({ tell: "answer", id, status: 206, contentRange, lastModified: "today" });
    this.logic.take(id, bytes.subarray(0, 10));
    this.logic.take(id, bytes.subarray(10));
    this.logic.tell({ tell: "answered", id });
  }

  tell(told: TextToldDto): TextViewDto {
    this.logic.tell(told);
    return this.settle();
  }

  key(chord: string) {
    const done = TextKeyDoneSchema.parse(this.logic.key(chord));
    this.settle();
    return done;
  }

  /** From a place in the first block to another one there. */
  span(from: [line: number, unit: number], to: [line: number, unit: number]): TextSpanDto {
    const [{ id: block } = { id: -1 }] = this.view.blocks;
    return {
      from: { block, line: from[0], unit: from[1] },
      to: { block, line: to[0], unit: to[1] },
    };
  }
}

describe("the text logic as the web app calls it", () => {
  it("gives the lines of a file and copies what is selected", () => {
    const text = new Opened("one\r\ntwö 😀\nthree");
    const [block] = text.view.blocks;
    expect(text.view.blocks).toEqual([{ id: block?.id, before: 0 }]);
    expect(text.logic.block(block?.id ?? -1)).toBe("one\n\u0002twö 😀\n\u0002three\u0002");
    expect(text.view).toMatchObject({ isBeginning: true, wordWrap: true, selected: null });
    expect(text.view.show).toBeNull();
    const span = text.span([0, 1], [1, 6]);
    expect(text.tell({ tell: "selected", span }).selected).toEqual(span);
    expect(text.logic.copied()).toBe("ne\ntwö 😀");
    // The end of a line is the beginning of the next one (`TextLines.selected`).
    expect(text.tell({ tell: "selected", span: text.span([0, 1], [0, 4]) }).selected).toEqual(
      text.span([0, 1], [1, 0]),
    );
    expect(text.tell({ tell: "selected", span: null }).selected).toBeNull();
    expect(text.logic.copied()).toBe("");
  });

  it("keeps a byte order mark inside of a file as a character, as where files were joined", () => {
    const text = new Opened("\ufeffone\n\ufefftwo\n".repeat(20_000));
    const linesOf = ({ blocks }: TextViewDto) => blocks.map(({ id }) => text.logic.block(id));
    // The first is the mark of the file and no part of its text.
    expect(linesOf(text.view)[0]?.startsWith("one\n\u0002\ufefftwo\n")).toBe(true);
    text.key("End");
    // Each line begins with one, so each block does too.
    for (const block of linesOf(text.view)) expect(block.startsWith("\ufeff")).toBe(true);
    text.tell({ tell: "selected", span: text.span([0, 0], [0, 3]) });
    expect(text.logic.copied()).toMatch(/^\ufeff(on|tw)$/);
  });

  it("says what became of a key", () => {
    const text = new Opened("one");
    expect(text.key("PageDown")).toBe("scroll");
    expect(text.key("Home")).toBe("done");
    expect(text.key("F5")).toBe("notMine");
    expect(text.key("Ctrl+F")).toBe("notMine");
  });

  it("brings places of a large file into view and keeps the place", () => {
    const text = new Opened(NUMBERED);
    expect(text.view.frame.bar).toMatchObject({ position: 0, label: null });
    text.tell({ tell: "bar", position: 0.5 });
    expect(text.view.frame.bar?.label?.key).toBe("position");
    text.tell({ tell: "bar", position: null });
    text.tell({ tell: "touched", isTouched: true });
    text.tell({ tell: "touched", isTouched: false });
    text.tell({ tell: "seen", span: text.span([5, 0], [9, 0]) });
    expect(text.tell({ tell: "left" }).byte).toBeGreaterThan(0);
    expect(text.view.isBeginning).toBe(false);
  });

  it("shows the end of a text that is shorter than the place where it was left", async () => {
    for (const [content, last] of [
      ["one\ntwo", "two"],
      [NUMBERED, "line 30000"],
    ] as const) {
      const text = new Opened(content, 10 * NUMBERED.length);
      const { block = -1, line = -1 } = text.wentTo?.place?.to ?? {};
      const lines = text.logic.block(block).split("\n");
      expect(lines[line]?.replaceAll("\u0002", "")).toBe(last);
    }
    expect(await openedOwn("one\ntwo", 5000).shown()).toContain("two");
  });

  it("breaks long lines where the options say, at once", () => {
    const text = new Opened(`${"x".repeat(5000)}\nend`);
    const rows = () =>
      text.view.blocks.flatMap(({ id }) => text.logic.block(id).split("\u0002").slice(0, -1));
    expect(rows().map((row) => row.length)).toEqual([2048, 2049, 906, 3]);
    const options = { wordWrap: false, lineNumbers: false };
    text.tell({ tell: "options", options: { ...options, breakLinesAfter: 16 * 1024 } });
    expect(rows().map((row) => row.length)).toEqual([5001, 3]);
    text.tell({ tell: "options", options });
    expect(rows()).toHaveLength(4);
  });

  it("takes options, follows, and says what is odd and what failed", () => {
    const text = new Opened("one\n\u0001\u0002two");
    text.tell({ tell: "options", options: { wordWrap: false, lineNumbers: false } });
    expect(text.view).toMatchObject({ wordWrap: false, frame: { numberColumns: 0 } });
    text.tell({ tell: "follow", isOn: true });
    expect(text.view.wake).toEqual(expect.any(Number));
    text.tell({ tell: "follow", isOn: false });
    text.tell({ tell: "act", act: { do: "goToLine", line: 2 } });
    expect(text.arrivals).toEqual([{ came: "nowhere", reason: "No scans here" }]);
    expect(text.said).toContain("binary");
    expect(text.tell({ tell: "retry" }).frame.note?.isFailure).not.toBe(true);
  });

  it("searches 200 ms after the last letter, also when no key was told before it, as from a paste or a phone", () => {
    const clock = vi.spyOn(performance, "now").mockReturnValue(1000);
    try {
      const text = new Opened("one two");
      for (const [at, typed] of [
        [5000, "t"],
        [5150, "tw"],
      ] as const) {
        clock.mockReturnValue(at);
        expect(text.tell({ tell: "search", text: typed, matchCase: false }).wake).toBe(at + 200);
        expect(text.asked).not.toContain("token");
      }
      clock.mockReturnValue(5350);
      text.settle();
      // The first of what a search asks.
      expect(text.asked).toContain("token");
    } finally {
      clock.mockRestore();
    }
  });

  /** A text in memory with its source, and how it looks once all it asks is answered. */
  function openedOwn(text: string, byte = 0) {
    const logic = start();
    const options = { wordWrap: true, lineNumbers: true };
    logic.tell({ tell: "open", path: null, byte, options, encoding: null });
    const source = new OwnTextSource({
      text,
      tell: (told) => logic.tell(told),
      take: (id, bytes) => logic.take(id, bytes),
    });
    const settle = async (): Promise<TextViewDto> => {
      for (let left = 100; left > 0; left -= 1) {
        const { view } = logic.settle();
        if (view.asks.length === 0) return view;
        for (const ask of view.asks) {
          if (ask.ask === "read") await source.read(ask);
          if (ask.ask === "token") await source.token();
        }
      }
      throw new Error("It never settles");
    };
    const shown = async () => (await settle()).blocks.map(({ id }) => logic.block(id)).join("");
    return { logic, source, settle, shown };
  }

  it("shows and searches a text in memory", async () => {
    const { logic, settle, shown } = openedOwn("Straße\nSTRAẞE\n");
    expect(await shown()).toBe("Straße\n\u0002STRAẞE\n\u0002");
    const [block = { id: -1 }] = (await settle()).blocks;
    const span = (line: number) => ({
      from: { block: block.id, line, unit: 0 },
      to: { block: block.id, line, unit: 6 },
    });
    // All of it is in view.
    logic.tell({ tell: "seen", span: { from: span(0).from, to: span(1).to } });
    logic.tell({ tell: "search", text: "straße", matchCase: false });
    logic.tell({ tell: "act", act: { do: "findNext" } });
    const { current, found, news } = await settle();
    expect([current, found]).toEqual([span(0), [span(1)]]);
    expect(news?.search).toMatchObject({ state: "found", number: 1, count: 2 });
  });

  it.each([2_200, 220_000])(
    "shows another text of the same size, changed only at its front: %i bytes",
    async (size) => {
      const { source, settle, shown } = openedOwn("a".repeat(size));
      expect((await shown()).startsWith("aa")).toBe(true);
      source.set(`b${"a".repeat(size - 1)}`);
      const text = await shown();
      expect(text.startsWith("ba")).toBe(true);
      expect((await settle()).frame.note).toBeNull();
      // Set again before anything was read.
      source.set("one");
      source.set("two");
      expect(await shown()).toBe("two\u0002");
    },
  );

  it("does what a plugin says of a text in its screen, and tells how the view is", async () => {
    const { logic, settle } = openedOwn("tea\nmilk\nTea\n");
    const [block = { id: -1 }] = (await settle()).blocks;
    const at = (line: number) => ({ block: block.id, line, unit: 0 });
    logic.tell({ tell: "seen", span: { from: at(0), to: at(2) } });
    expect((await settle()).news).toMatchObject({ place: 0, size: 13, encoding: "utf-8", isSmall: true });
    logic.tell({ tell: "search", text: "tea", matchCase: false });
    logic.tell({ tell: "act", act: { do: "findNext" } });
    await settle();
    logic.tell({ tell: "act", act: { do: "findNext" } });
    expect((await settle()).news?.search).toEqual({ state: "found", number: 2, count: 2 });
    logic.tell({ tell: "act", act: { do: "select", range: { from: 4, to: 8 } } });
    logic.tell({ tell: "follow", isOn: true });
    logic.tell({ tell: "act", act: { do: "goToLine", line: 9 } });
    const { news, arrival } = await settle();
    expect(news?.selection).toEqual({ from: 4, to: 8 });
    expect(arrival).toEqual({ came: "there", at: { line: 3, lines: 3 } });
  });

  it("takes a text in memory for text whatever is in it", async () => {
    const { settle, shown } = openedOwn("a\0b\u0001\u0002");
    await shown();
    expect((await settle()).frame.note).toBeNull();
  });

  it("does not let pass what is no message", () => {
    const text = new Opened("one");
    const wrong = { tell: "seen", spam: null } as unknown as TextToldDto;
    expect(() => text.logic.tell(wrong)).toThrow('does not understand "seen"');
  });

  it("takes little memory for a large file", () => {
    const text = new Opened(NUMBERED);
    expect(text.logic.memory).toBeLessThan(16 * 1024 * 1024);
  });
});

/** Of the bytes of a step. */
const hex = (base64: string) => Buffer.from(base64, "base64").toString("hex");

function fileToEdit(bytes: Uint8Array, name = "utf-8"): TextToEdit {
  const encoding = TextEncodingSchema.parse(name);
  const isOneByte = !name.startsWith("utf");
  const upper = Uint8Array.from({ length: 128 }, (_, at) => at + 128);
  const letters = isOneByte ? { upper: new TextDecoder(name).decode(upper) } : {};
  return { bytes, encoding, ...letters, number: 0, steps: [] };
}

/** What the core has after the steps of all answers. */
function kept(original: Uint8Array, answers: readonly TextEditedDto[]): Buffer {
  return answers
    .flatMap(({ steps }) => steps)
    .reduce(
      (text, { at, went, came }) =>
        Buffer.concat([text.subarray(0, at), Buffer.from(came, "base64"), text.subarray(at + went)]),
      Buffer.from(original),
    );
}

describe("the logic of the editable text as the web app calls it", () => {
  it.each(CASES)("$name", ({ encoding, original, inputs, steps, bytes }) => {
    const logic = startEdit();
    const file = Buffer.from(original, "hex");
    logic.open(fileToEdit(file, encoding));
    const answers = inputs.map((input) => {
      if (typeof input === "object" && "places" in input)
        return logic.tell({ tell: "replace", places: input.places, with: input.with });
      if (typeof input === "object") {
        const answer = logic.typed(
          input.after,
          input.caret,
          "composition" in input ? input.composition : undefined,
        );
        expect(logic.text()).toBe(input.after);
        return answer;
      }
      return logic.tell({ tell: input as "undo" | "redo" | "toUtf8" });
    });
    for (const answer of answers) expect(TextEditedSchema.parse(answer)).toEqual(answer);
    const made = answers.flatMap((answer) => answer.steps);
    expect(
      made.map(({ number, at, went, came, kind, group }) => [number, at, went, hex(came), kind, group]),
    ).toEqual(steps);
    expect(kept(file, answers).toString("hex")).toBe(bytes);
  });

  it("replaces 20,000 places of the largest file that is edited in one step", () => {
    const file = Buffer.from("twelve: x..\r\n".repeat(20_000).slice(0, 256 * 1024));
    const logic = startEdit();
    logic.open(fileToEdit(file));
    const places = [...logic.text().matchAll(/x/g)].flatMap(({ index }) => [index, index + 1]);
    const started = performance.now();
    const replaced = logic.tell({ tell: "replace", places, with: "yz" });
    const took = performance.now() - started;
    const count = places.length / 2;
    expect(count).toBeGreaterThan(18_000);
    expect(replaced).toMatchObject({ size: file.length + count, lastNumber: 1 });
    expect(replaced.steps).toHaveLength(1);
    // Base64 of one step takes a third more, and the core counts its bytes.
    expect(replaced.steps[0]?.came.length).toBeLessThan(500_000);
    expect(logic.tell({ tell: "undo" }).steps).toHaveLength(1);
    expect(logic.text()).toBe(file.toString().replaceAll("\r\n", "\n"));
    expect(took).toBeLessThan(2_000);
  });

  it("goes on from what was kept, over a save and over a file of another program", () => {
    const file = Buffer.from("a\r\n");
    const first = startEdit();
    first.open(fileToEdit(file));
    const typed = [first.typed("ab\n", 2), first.typed("ab \n", 3)];
    const logic = startEdit();
    const opened = logic.open({ ...fileToEdit(file), steps: typed.flatMap(({ steps }) => steps) });
    expect(opened).toMatchObject({ lastNumber: 2, isChanged: true, canUndo: true, lineEnd: "crlf", size: 5 });
    expect(logic.text()).toBe("ab \n");
    expect(logic.tell({ tell: "oneStep" }).steps).toMatchObject([{ number: 2, at: 1, went: 0 }]);
    const saved = logic.tell({ tell: "saved", number: 2 });
    expect(saved).toMatchObject({ isChanged: false, canUndo: true });
    expect(saved.saved).not.toBe(opened.saved);
    logic.typed("ab c\n", 4);
    expect(logic.stepOf(Buffer.from("ab \r\n"), 2)).toBe(2);
    expect(logic.stepOf(Buffer.from("theirs"), 2)).toBeUndefined();
    expect(logic.digestAfter(2)).toBe(saved.saved);
    expect(logic.digestAfter(99)).toBe("");
    const { lastNumber } = logic.tell({ tell: "oneStep" });
    const over = logic.keepOver(Buffer.from("theirs"));
    expect(over).toMatchObject({ lastNumber: lastNumber + 1, isChanged: true });
    expect(over.steps).toMatchObject([{ number: lastNumber + 1 }]);
    expect(logic.text()).toBe("ab c\n");
    expect(logic.tell({ tell: "undo" }).shown).toBeDefined();
    expect(logic.text()).toBe("theirs");
  });

  it("keeps half of a letter and says where a place is", () => {
    const logic = startEdit();
    logic.open(fileToEdit(Buffer.from("a\nb")));
    const half = logic.typed("a\nb\ud83d", 4);
    expect(half).toMatchObject({ steps: [], lacking: ["\ufffd"], isChanged: true });
    expect(logic.text()).toBe("a\nb\ud83d");
    expect(logic.typed("a\nb\ud83d\ude00", 5).lacking).toEqual([]);
    expect(logic.placeOf(5)).toEqual({ line: 2, column: 3 });
    expect(logic.startOfLine(2)).toBe(2);
    expect([logic.byteOf(2), logic.unitAt(2)]).toEqual([2, 2]);
  });

  it("refuses what is none of the contract", () => {
    const logic = startEdit();
    expect(() => logic.tell({ tell: "undo" })).toThrow("does not take");
    logic.open(fileToEdit(Buffer.from("a")));
    expect(() => logic.tell({ tell: "saved", number: 9 })).toThrow("does not take");
  });
});
