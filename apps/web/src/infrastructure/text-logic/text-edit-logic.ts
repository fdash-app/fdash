/**
 * The logic of an editable text (`rust/shared/text-edit-web`) as WebAssembly, as `TextLogic` is that of a text to read: one instance
 * for each text, and after a call that threw it is of no more use.
 */

import type { ChangedStepDto, TextEditedDto, TextEditToldDto, TextEncodingDto } from "@fdash-app/contracts";
import { LogicCode } from "./logic-code.ts";

/** No import, as in `text-logic.ts`. */
const code = new LogicCode(new URL("./text-edit-logic.wasm", import.meta.url));

interface Exports {
  readonly memory: WebAssembly.Memory;
  input(bytes: number): number;
  file(bytes: number): number;
  text(units: number): number;
  tell(): number;
  output_length(): number;
  units(): number;
  units_length(): number;
  line_of(unit: number): number;
  column_of(unit: number): number;
  step_of(saved: number): number;
  digest_after(number: number): number;
  unit_at(byte: number): number;
  byte_of(unit: number): number;
  start_of_line(line: number): number;
}

/** A file as it is opened to be edited, with what was kept of it. */
export interface TextToEdit {
  readonly bytes: Uint8Array;
  readonly encoding: TextEncodingDto;
  /** The letters of the bytes from 0x80 on, of an encoding in which each has one byte. */
  readonly upper?: string | undefined;
  /** The number of the step that the bytes stand for; 0 when none was kept. */
  readonly number: number;
  readonly steps: readonly ChangedStepDto[];
}

/** Every message but those that something goes beside, which have a function of their own. */
type Told = Exclude<TextEditToldDto, { readonly tell: "open" | "typed" | "keepOver" }>;

/** So many units become a string at once: a call has room for that many arguments everywhere. */
const UNITS_AT_ONCE = 8_192;

const encoder = new TextEncoder();
const decoder = new TextDecoder("utf-8", { ignoreBOM: true });

export class TextEditLogic {
  readonly #calls: Exports;

  constructor(instance: WebAssembly.Instance) {
    this.#calls = instance.exports as unknown as Exports;
  }

  /** Fetches and compiles the code, for a text that will be edited soon. */
  static prepare(): void {
    code.prepare();
  }

  static async start(): Promise<TextEditLogic> {
    return new TextEditLogic(await code.instantiate());
  }

  #put(bytes: Uint8Array, at: number): void {
    new Uint8Array(this.#calls.memory.buffer).set(bytes, at);
  }

  #tell(told: TextEditToldDto): TextEditedDto {
    const message = encoder.encode(JSON.stringify(told));
    this.#put(message, this.#calls.input(message.length));
    const answer = this.#answer(this.#calls.tell());
    if (answer === "") throw new Error(`The logic of the editable text does not take "${told.tell}"`);
    return JSON.parse(answer) as TextEditedDto;
  }

  #answer(from: number): string {
    return decoder.decode(new Uint8Array(this.#calls.memory.buffer, from, this.#calls.output_length()));
  }

  open({ bytes, encoding, upper, number, steps }: TextToEdit): TextEditedDto {
    this.#put(bytes, this.#calls.file(bytes.length));
    const letters = upper === undefined ? {} : { upper };
    return this.#tell({ tell: "open", encoding, ...letters, number, steps: [...steps] });
  }

  /** The whole text after an input, with the cursor and the number of the letters that are being composed. */
  typed(text: string, caret: number, composition?: number): TextEditedDto {
    const at = this.#calls.text(text.length);
    // Unit by unit: an encoder would replace half of a letter that is still to come whole.
    const units = new Uint16Array(this.#calls.memory.buffer, at, text.length);
    for (let unit = 0; unit < text.length; unit++) units[unit] = text.charCodeAt(unit);
    return this.#tell({ tell: "typed", caret, ...(composition === undefined ? {} : { composition }) });
  }

  /** Another program wrote these bytes, and the user keeps the text. */
  keepOver(bytes: Uint8Array): TextEditedDto {
    this.#put(bytes, this.#calls.file(bytes.length));
    return this.#tell({ tell: "keepOver" });
  }

  /** The step after which these bytes of a file were the text: `saved`, that of the last save, or the latest one since. */
  stepOf(bytes: Uint8Array, saved: number): number | undefined {
    this.#put(bytes, this.#calls.file(bytes.length));
    const step = this.#calls.step_of(saved);
    return step < 0 ? undefined : step;
  }

  /** The SHA-256 of the text as it was after the step `number`; empty when nobody knows that any more. */
  digestAfter(number: number): string {
    return this.#answer(this.#calls.digest_after(number));
  }

  tell(told: Told): TextEditedDto {
    return this.#tell(told);
  }

  /** The text as it is to be shown. */
  text(): string {
    const from = this.#calls.units();
    const units = new Uint16Array(this.#calls.memory.buffer, from, this.#calls.units_length());
    let text = "";
    for (let at = 0; at < units.length; at += UNITS_AT_ONCE)
      text += String.fromCharCode(...units.subarray(at, at + UNITS_AT_ONCE));
    return text;
  }

  /** The line and the letter in it of a place, both counted from 1. */
  placeOf(unit: number): { readonly line: number; readonly column: number } {
    return { line: this.#calls.line_of(unit), column: this.#calls.column_of(unit) };
  }

  /** The letter that a byte of the file belongs to, and the first byte of a letter. */
  unitAt(byte: number): number {
    return this.#calls.unit_at(byte);
  }

  byteOf(unit: number): number {
    return this.#calls.byte_of(unit);
  }

  /** Where a line begins, counted from 1; the last one for a higher number. */
  startOfLine(line: number): number {
    return this.#calls.start_of_line(line);
  }
}
