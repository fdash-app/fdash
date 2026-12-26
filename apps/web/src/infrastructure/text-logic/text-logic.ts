/**
 * The shared text logic (`apps/desktop-native/crates/text-web`) as WebAssembly: calls with texts and bytes instead of
 * places in its memory. One instance for each text, so its memory goes with it; the code is compiled once.
 */

import wasmUrl from "./text-logic.wasm?url";
import type { Spots, TextView, ToolName } from "./text-view.ts";

interface Exports {
  readonly memory: WebAssembly.Memory;
  input(length: number): number;
  output_length(): number;
  open(place: number, wordWrap: boolean, lineNumbers: boolean, now: number): void;
  set_options(wordWrap: boolean, lineNumbers: boolean): void;
  block(id: number): number;
  seen(...spots: Spots): void;
  touched(isTouched: boolean): void;
  selected(...spots: Spots): void;
  unselected(): void;
  bar_held(position: number): void;
  tool(): void;
  focused(isField: boolean): void;
  key(): number;
  edited(): void;
  tell(): void;
  ranged(id: number, size: number, versionLength: number): void;
  range_failed(id: number): void;
  token_given(seconds: number): void;
  token_failed(): void;
  progressed(scan: number, read: number, of: number): void;
  found_line(scan: number, line: number, byte: number, lines: number): void;
  found_matches(scan: number): void;
  found_counts(scan: number, all: number): void;
  scan_failed(scan: number, why: number): void;
  settle(now: number): number;
  copied(): number;
}

let compiled: Promise<WebAssembly.Module> | undefined;

function compile(): Promise<WebAssembly.Module> {
  compiled ??= WebAssembly.compileStreaming(fetch(wasmUrl)).catch((error: unknown) => {
    compiled = undefined;
    throw error;
  });
  return compiled;
}

/** What became of a key; to scroll is the browser's work. */
export type KeyDone = "notMine" | "done" | "scrolls";
const KEYS: readonly KeyDone[] = ["notMine", "done", "scrolls"];

const encoder = new TextEncoder();
const decoder = new TextDecoder();

export class TextLogic {
  readonly #calls: Exports;

  private constructor(calls: Exports) {
    this.#calls = calls;
  }

  /** Fetches and compiles the code, for a text that will be opened soon. */
  static prepare(): void {
    compile().catch(() => undefined);
  }

  static async start(): Promise<TextLogic> {
    const instance = await WebAssembly.instantiate(await compile());
    return new TextLogic(instance.exports as unknown as Exports);
  }

  read(from: number, length: number): string {
    return decoder.decode(new Uint8Array(this.#calls.memory.buffer, from, length));
  }

  write(...parts: readonly Uint8Array[]): void {
    let at = this.#calls.input(parts.reduce((sum, part) => sum + part.length, 0));
    for (const part of parts) {
      new Uint8Array(this.#calls.memory.buffer).set(part, at);
      at += part.length;
    }
  }

  #say(text: string): void {
    this.write(encoder.encode(text));
  }

  #taken(from: number): string | undefined {
    return from === 0 ? undefined : this.read(from, this.#calls.output_length());
  }

  /** The bytes of memory it has now. */
  get memory(): number {
    return this.#calls.memory.buffer.byteLength;
  }

  open(place: number, options: { readonly wordWrap: boolean; readonly lineNumbers: boolean }, now: number) {
    this.#calls.open(place, options.wordWrap, options.lineNumbers, now);
  }

  setOptions({
    wordWrap,
    lineNumbers,
  }: {
    readonly wordWrap: boolean;
    readonly lineNumbers: boolean;
  }): void {
    this.#calls.set_options(wordWrap, lineNumbers);
  }

  /** The lines of a block, with marks between them. */
  block = (id: number) => this.#taken(this.#calls.block(id)) ?? "";
  /** From the first row that is seen to the one behind the last. */
  seen = (spots: Spots) => this.#calls.seen(...spots);
  touched = (isTouched: boolean) => this.#calls.touched(isTouched);
  selected = (spots: Spots) => this.#calls.selected(...spots);
  unselected = () => this.#calls.unselected();
  /** The thumb of the bar is held at this part of its way, or let go. */
  barHeld = (position: number | null) => this.#calls.bar_held(position ?? -1);
  focused = (isField: boolean) => this.#calls.focused(isField);

  tool(name: ToolName): void {
    this.#say(name);
    this.#calls.tool();
  }

  key(chord: string): KeyDone {
    this.#say(chord);
    return KEYS[this.#calls.key()] ?? "notMine";
  }

  edited(text: string): void {
    this.#say(text);
    this.#calls.edited();
  }

  tell(news: string): void {
    this.#say(news);
    this.#calls.tell();
  }

  ranged(id: number, size: number, version: string, bytes: Uint8Array): void {
    const named = encoder.encode(version);
    this.write(named, bytes);
    this.#calls.ranged(id, size, named.length);
  }

  rangeFailed(id: number, message: string): void {
    this.#say(message);
    this.#calls.range_failed(id);
  }

  tokenGiven(token: string, seconds: number): void {
    this.#say(token);
    this.#calls.token_given(seconds);
  }

  tokenFailed(message: string): void {
    this.#say(message);
    this.#calls.token_failed();
  }

  progressed(scan: number, progress: { readonly read: number; readonly of: number } | "waiting"): void {
    if (progress === "waiting") this.#calls.progressed(scan, 0, -1);
    else this.#calls.progressed(scan, progress.read, progress.of);
  }

  foundLine(scan: number, line: number, byte: number, lines: number | undefined): void {
    this.#calls.found_line(scan, line, byte, lines ?? -1);
  }

  foundMatches(scan: number, pairs: readonly number[]): void {
    this.write(new Uint8Array(Float64Array.from(pairs).buffer));
    this.#calls.found_matches(scan);
  }

  foundCounts(scan: number, all: number, threes: readonly number[]): void {
    this.write(new Uint8Array(Float64Array.from(threes).buffer));
    this.#calls.found_counts(scan, all);
  }

  scanFailed(scan: number, why: "token" | "changed" | "lasting", message: string): void {
    this.#say(message);
    this.#calls.scan_failed(scan, ["token", "changed", "lasting"].indexOf(why));
  }

  settle(now: number): TextView {
    return JSON.parse(this.#taken(this.#calls.settle(now)) ?? "null") as TextView;
  }

  copied(): string | undefined {
    return this.#taken(this.#calls.copied());
  }
}
