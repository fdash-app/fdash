/**
 * Answers what the text logic asks for a text that is no file but in memory: the same questions as `TextSource`, with
 * answers in the same form (ADR-0051), so the logic does not know the difference. Case is ignored by the browser's regular
 * expressions, which fold letters as the core does (`rust/vectors/text-search.json` has the cases of both).
 */

import {
  routes,
  SCREEN_LIMITS,
  type TextAskDto,
  type TextLinesItem,
  type TextMatchesItem,
  type TextToldDto,
} from "@fdash-app/contracts";
import type { TextAnswers, TextReads } from "./text-source.ts";

type Read = Extract<TextAskDto, { ask: "read" }>;
type Head = Omit<Extract<TextToldDto, { tell: "answer" }>, "tell" | "id">;

export interface OwnTextSourceOptions extends TextAnswers {
  readonly text: string;
}

/** A match: where it begins and how many bytes it has. */
type Match = readonly [byte: number, bytes: number];

const encoder = new TextEncoder();

/** A text that may be shown, with its bytes. */
function taken(text: string): [text: string, bytes: Uint8Array] {
  // Half of a pair has no bytes.
  const whole = text.toWellFormed();
  const bytes = encoder.encode(whole);
  const most = SCREEN_LIMITS.ownTextBytes;
  if (bytes.length > most)
    throw new RangeError(`A text has at most ${most} bytes in UTF-8, this one has ${bytes.length}`);
  return [whole, bytes];
}

export class OwnTextSource implements TextReads {
  readonly #options: OwnTextSourceOptions;
  /** The questions whose answers somebody waits for. */
  readonly #running = new Set<number>();
  #text: string;
  #bytes: Uint8Array;

  constructor(options: OwnTextSourceOptions) {
    this.#options = options;
    [this.#text, this.#bytes] = taken(options.text);
  }

  /** Takes another text and says so: neither its size nor its bytes have to tell it. */
  set(text: string): void {
    const before = this.#text;
    [this.#text, this.#bytes] = taken(text);
    if (this.#text === before) return;
    this.#options.tell({ tell: "replaced" });
  }

  /** Nobody waits for any answer any more. */
  end(): void {
    this.#running.clear();
  }

  cancel(id: number): void {
    this.#running.delete(id);
  }

  /** Scans need no permission here. */
  async token(): Promise<void> {
    await Promise.resolve();
    this.#options.tell({ tell: "token", token: "own", seconds: 3600 });
  }

  async read({ id, path, query, range }: Read): Promise<void> {
    const { tell, take } = this.#options;
    this.#running.add(id);
    // As every answer it comes after the question was asked, not while it is.
    await Promise.resolve();
    if (!this.#running.delete(id)) return;
    const [head, bytes] = range === null ? this.#scan(path, query) : this.#part(range);
    tell({ tell: "answer", id, ...head });
    take(id, bytes);
    tell({ tell: "answered", id });
  }

  #part(range: string): readonly [Head, Uint8Array] {
    const [from = 0, last = 0] = range.replace("bytes=", "").split("-").map(Number);
    const size = this.#bytes.length;
    if (from >= size)
      return [{ status: 416, contentRange: `bytes */${size}`, lastModified: null }, new Uint8Array()];
    const bytes = this.#bytes.slice(from, last + 1);
    const contentRange = `bytes ${from}-${from + bytes.length - 1}/${size}`;
    return [{ status: 206, contentRange, lastModified: null }, bytes];
  }

  #scan(path: string, query: Read["query"]): readonly [Head, Uint8Array] {
    const items = path === routes.textLines.path ? this.#lines(query) : this.#matches(query);
    const lines = items.map((item) => `${JSON.stringify(item)}\n`).join("");
    return [{ status: 200, contentRange: null, lastModified: null }, encoder.encode(lines)];
  }

  #lines({ byte, line }: Read["query"]): TextLinesItem[] {
    const starts = [0];
    const size = this.#bytes.length;
    for (let at = this.#bytes.indexOf(10); at >= 0 && at + 1 < size; at = this.#bytes.indexOf(10, at + 1)) {
      starts.push(at + 1);
    }
    const lines = starts.length;
    const found = line === undefined ? starts.filter((start) => start <= Number(byte)).length : Number(line);
    const number = Math.min(found, lines);
    return [
      { type: "line", line: number, byte: starts[number - 1] ?? 0, lines },
      { type: "end", size },
    ];
  }

  #matches({ query = "", matchCase, from, to, direction, limit }: Read["query"]): TextMatchesItem[] {
    const size = this.#bytes.length;
    const all = this.#find(query, matchCase === "true");
    const [first, end] = [Number(from ?? 0), Number(to ?? size)];
    const inside = all.filter(([byte]) => byte >= first && byte < end);
    if (limit === "0") {
      const part = { type: "part", byte: 0, bytes: size, matches: inside.length } as const;
      return [...(inside.length > 0 ? [part] : []), { type: "end", size, matches: inside.length }];
    }
    const wanted = direction === "back" ? inside.reverse() : inside;
    const matches = wanted
      .slice(0, Number(limit))
      .map(([byte, bytes]) => ({ type: "match", byte, bytes }) as const);
    return [...matches, { type: "end", size }];
  }

  #find(query: string, matchCase: boolean): Match[] {
    const plain = query.toWellFormed().replaceAll(/[\\^$.*+?()[\]{}|/]/g, String.raw`\$&`);
    const found: Match[] = [];
    let [unit, byte] = [0, 0];
    for (const match of this.#text.matchAll(new RegExp(plain, matchCase ? "gu" : "giu"))) {
      byte += encoder.encode(this.#text.slice(unit, match.index)).length;
      const bytes = encoder.encode(match[0]).length;
      found.push([byte, bytes]);
      byte += bytes;
      unit = match.index + match[0].length;
    }
    return found;
  }
}
