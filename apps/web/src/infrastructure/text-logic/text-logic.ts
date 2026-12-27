/**
 * The text logic (`rust/shared/text-web`) as WebAssembly: calls with the messages of the contract
 * (`text-logic.ts` of the contracts) instead of places in its memory. One instance for each text, so its memory goes with
 * it; the code is compiled once. A call throws when the logic fails, and then the instance is of no more use.
 */

import type { TextKeyDoneDto, TextToldDto, TextViewDto } from "@fdash-app/contracts";

/** No import: tests that use another logic run without the file, which the build makes. */
const CODE = new URL("./text-logic.wasm", import.meta.url);

interface Exports {
  readonly memory: WebAssembly.Memory;
  input(length: number): number;
  output_length(): number;
  tell(now: number): number;
  take(id: number): void;
  settle(now: number): number;
  block(id: number): number;
  copied(): number;
}

let compiled: Promise<WebAssembly.Module> | undefined;

function compile(): Promise<WebAssembly.Module> {
  compiled ??= WebAssembly.compileStreaming(fetch(CODE)).catch((error: unknown) => {
    compiled = undefined;
    throw error;
  });
  return compiled;
}

const encoder = new TextEncoder();
/** A mark at the start of a block is a character of the text, which the places in the text count. */
const decoder = new TextDecoder("utf-8", { ignoreBOM: true });
/** The logic counts whole milliseconds. */
const now = () => Math.round(performance.now());

export class TextLogic {
  readonly #calls: Exports;

  constructor(instance: WebAssembly.Instance) {
    this.#calls = instance.exports as unknown as Exports;
  }

  /** Fetches and compiles the code, for a text that will be opened soon. */
  static prepare(): void {
    compile().catch(() => undefined);
  }

  static async start(): Promise<TextLogic> {
    return new TextLogic(await WebAssembly.instantiate(await compile()));
  }

  #read(from: number): string {
    return decoder.decode(new Uint8Array(this.#calls.memory.buffer, from, this.#calls.output_length()));
  }

  #write(bytes: Uint8Array): void {
    const at = this.#calls.input(bytes.length);
    new Uint8Array(this.#calls.memory.buffer).set(bytes, at);
  }

  /** The bytes of memory it has now. */
  get memory(): number {
    return this.#calls.memory.buffer.byteLength;
  }

  tell(told: TextToldDto): void {
    this.#told(told);
  }

  key(chord: string, inField: boolean): TextKeyDoneDto {
    return this.#told({ tell: "key", chord, inField });
  }

  #told(told: TextToldDto): TextKeyDoneDto {
    this.#write(encoder.encode(JSON.stringify(told)));
    const done = this.#read(this.#calls.tell(now()));
    if (done === "") throw new Error(`The text logic does not understand "${told.tell}"`);
    return done as TextKeyDoneDto;
  }

  /** The next bytes of the answer to a question. */
  take(id: number, bytes: Uint8Array): void {
    this.#write(bytes);
    this.#calls.take(id);
  }

  /** What is to be asked and drawn after all that was told. */
  settle(): { readonly view: TextViewDto; readonly now: number } {
    const at = now();
    return { view: JSON.parse(this.#read(this.#calls.settle(at))) as TextViewDto, now: at };
  }

  /** The lines of a block, with marks between them. */
  block(id: number): string {
    return this.#read(this.#calls.block(id));
  }

  /** The selected text; empty when it is not to be copied. */
  copied(): string {
    return this.#read(this.#calls.copied());
  }
}
