/**
 * The logic of an editable text in a few lines, for tests of what is around it: the real one is `rust/shared/text-edit`. Every input is
 * an undo of its own, and a text that is not UTF-8 has the letters of Latin-1.
 */
import type { ChangedStepDto, TextEditedDto, TextEncodingDto } from "@fdash-app/contracts";
import type { EditLogic } from "../changed-texts/index.ts";

/** Stands for a SHA-256: other bytes, another name. */
export function fakeDigest(bytes: Uint8Array): string {
  let hash = 0x811c9dc5;
  for (const byte of bytes) hash = Math.imul(hash ^ byte, 0x01000193) >>> 0;
  return `${hash.toString(16).padStart(8, "0")}${bytes.length.toString(16).padStart(56, "0")}`;
}

export const utf8 = (text: string): Uint8Array =>
  Uint8Array.from(encodeURIComponent(text.toWellFormed()).match(/%..|./gu) ?? [], (part) =>
    part.length === 3 ? Number.parseInt(part.slice(1), 16) : part.charCodeAt(0),
  );
const hex = (bytes: Uint8Array) => Array.from(bytes, (byte) => byte.toString(16).padStart(2, "0"));
export const fromUtf8 = (bytes: Uint8Array): string =>
  decodeURIComponent(
    hex(bytes)
      .map((byte) => `%${byte}`)
      .join(""),
  );

/** The bytes of a step as only these fakes read them: two digits each. */
const toCame = (bytes: Uint8Array): string => hex(bytes).join("");
const fromCame = (came: string) =>
  Uint8Array.from(came.match(/../g) ?? [], (byte) => Number.parseInt(byte, 16));
const same = (a: Uint8Array, b: Uint8Array) => fakeDigest(a) === fakeDigest(b);

/** The bytes after a step. */
export function withStep(bytes: Uint8Array, { at, went, came }: ChangedStepDto): Uint8Array {
  if (at + went > bytes.length) throw new Error("The step does not fit the text");
  return Uint8Array.from([...bytes.subarray(0, at), ...fromCame(came), ...bytes.subarray(at + went)]);
}

function between(before: Uint8Array, after: Uint8Array): Pick<ChangedStepDto, "at" | "went" | "came"> {
  const most = Math.min(before.length, after.length);
  let at = 0;
  while (at < most && before[at] === after[at]) at += 1;
  let end = 0;
  while (end < most - at && before.at(-1 - end) === after.at(-1 - end)) end += 1;
  return { at, went: before.length - end - at, came: toCame(after.subarray(at, after.length - end)) };
}

interface State {
  readonly number: number;
  readonly bytes: Uint8Array;
  readonly text: string;
  readonly encoding: TextEncodingDto;
}

const isLacking = (letter: string, encoding: TextEncodingDto) =>
  encoding !== "utf-8" && (letter.codePointAt(0) ?? 0) > 0xff;

function bytesOf(text: string, encoding: TextEncodingDto): Uint8Array {
  if (encoding === "utf-8") return utf8(text);
  const letters = [...text].filter((letter) => !isLacking(letter, encoding));
  return Uint8Array.from(letters, (letter) => letter.charCodeAt(0));
}

function textOf(bytes: Uint8Array, encoding: TextEncodingDto): string {
  return encoding === "utf-8" ? fromUtf8(bytes) : String.fromCharCode(...bytes);
}

export class FakeEditLogic implements EditLogic {
  /** Every call throws from now on. */
  isBroken = false;
  #states: State[] = [];
  #undone: State[] = [];
  #undo: State[] = [];
  #saved: Uint8Array = new Uint8Array();

  get #now(): State {
    const now = this.#states.at(-1);
    if (now === undefined || this.isBroken) throw new Error("the logic broke");
    return now;
  }

  #edited(steps: readonly ChangedStepDto[], caret?: number): TextEditedDto {
    const { number, bytes, text, encoding } = this.#now;
    const lacking = [...new Set([...text].filter((letter) => isLacking(letter, encoding)))];
    return {
      steps: [...steps],
      ...(caret === undefined ? {} : { shown: { caret } }),
      lastNumber: number,
      isChanged: lacking.length > 0 || !same(bytes, this.#saved),
      canUndo: this.#undo.length > 0,
      canRedo: this.#undone.length > 0,
      encoding,
      lacking,
      lineEnd: "lf",
      hasMixedLineEnds: false,
      size: bytes.length,
      saved: fakeDigest(this.#saved),
    };
  }

  /** Makes a step to another state, or none when the file would have the same bytes. */
  #go(text: string, encoding: TextEncodingDto, kind: ChangedStepDto["kind"]): ChangedStepDto[] {
    const now = this.#now;
    const bytes = bytesOf(text, encoding);
    if (same(bytes, now.bytes) && encoding === now.encoding) {
      this.#states[this.#states.length - 1] = { ...now, text };
      return [];
    }
    const number = now.number + 1;
    this.#states.push({ number, bytes, text, encoding });
    const other = encoding === now.encoding ? {} : { encoding };
    return [{ number, ...between(now.bytes, bytes), kind, group: number, ...other }];
  }

  open({ bytes, encoding, number, steps }: Parameters<EditLogic["open"]>[0]): TextEditedDto {
    this.#states = [{ number, bytes, text: textOf(bytes, encoding), encoding }];
    [this.#undo, this.#undone, this.#saved] = [[], [], bytes];
    for (const step of steps) {
      const now = this.#now;
      if (step.number !== now.number + 1) throw new Error("A step is missing");
      const [after, letters] = [withStep(now.bytes, step), step.encoding ?? now.encoding];
      this.#undo.push(now);
      this.#states.push({
        number: step.number,
        bytes: after,
        text: textOf(after, letters),
        encoding: letters,
      });
    }
    return this.#edited([]);
  }

  typed(text: string): TextEditedDto {
    const before = this.#now;
    this.#undo.push(before);
    this.#undone = [];
    return this.#edited(this.#go(text, before.encoding, "typed"));
  }

  keepOver(bytes: Uint8Array): TextEditedDto {
    const { number, text, encoding } = this.#now;
    this.#states = [{ number, bytes, text: textOf(bytes, encoding), encoding }];
    [this.#undo, this.#undone, this.#saved] = [[this.#now], [], bytes];
    return this.#edited(this.#go(text, encoding, "typed"));
  }

  stepOf(bytes: Uint8Array, saved: number): number | undefined {
    if (same(bytes, this.#saved)) return saved;
    return this.#states.findLast((state) => state.number > saved && same(state.bytes, bytes))?.number;
  }

  digestAfter(number: number): string {
    const then = this.#states.find((state) => state.number === number);
    return then === undefined ? "" : fakeDigest(then.bytes);
  }

  tell(told: Parameters<EditLogic["tell"]>[0]): TextEditedDto {
    const now = this.#now;
    switch (told.tell) {
      case "undo":
      case "redo": {
        const [from, to] = told.tell === "undo" ? [this.#undo, this.#undone] : [this.#undone, this.#undo];
        const state = from.pop();
        if (state === undefined) return this.#edited([]);
        to.push(now);
        return this.#edited(this.#go(state.text, state.encoding, told.tell), state.text.length);
      }
      case "replace": {
        // From the last place on, so that those before keep their units.
        let text = now.text;
        for (let at = told.places.length - 2; at >= 0; at -= 2)
          text = text.slice(0, told.places[at]) + told.with + text.slice(told.places[at + 1]);
        this.#undo.push(now);
        this.#undone = [];
        return this.#edited(this.#go(text, now.encoding, "typed"), 0);
      }
      case "toUtf8":
        this.#undo.push(now);
        return this.#edited(this.#go(now.text, "utf-8", "typed"), 0);
      case "saved":
        this.#saved = this.#states.find(({ number }) => number === told.number)?.bytes ?? this.#saved;
        return this.#edited([]);
      case "oneStep": {
        const step = between(this.#saved, now.bytes);
        return this.#edited([{ number: now.number, ...step, kind: "typed", group: now.number }]);
      }
    }
  }

  text(): string {
    return this.#now.text;
  }

  placeOf(unit: number): { readonly line: number; readonly column: number } {
    const before = this.#now.text.slice(0, unit).split("\n");
    return { line: before.length, column: (before.at(-1)?.length ?? 0) + 1 };
  }

  startOfLine(line: number): number {
    const lines = this.#now.text.split("\n").slice(0, line);
    return lines.slice(0, -1).reduce((sum, one) => sum + one.length + 1, 0);
  }

  unitAt(byte: number): number {
    const { bytes, encoding } = this.#now;
    return textOf(bytes.slice(0, byte), encoding).length;
  }

  byteOf(unit: number): number {
    return bytesOf(this.#now.text.slice(0, unit), this.#now.encoding).length;
  }
}
