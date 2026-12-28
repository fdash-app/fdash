import {
  type pluginRuntime,
  SCREEN_LIMITS,
  type ScreenTextNews,
  type ScreenTextSource,
  utf8Length,
} from "@fdash-app/contracts";
import { type OpenFile, type ReadText, sourceOf, textBytesOf } from "./open-file.ts";
import { pluginError } from "./plugin-error.ts";
import type { TextEncoding } from "./text-scans.ts";
import { concatBytes, utf8Bytes, utf8Text } from "./utf8.ts";

/** A line of a text, without its line break (`\n` or `\r\n`). */
export interface NumberedLine {
  /** The first line is 1, as in the text viewer. */
  readonly number: number;
  readonly text: string;
}

/** The text of a file. fdash finds out its encoding, unless one is given, and decodes it. */
export interface Text {
  /**
   * How the bytes of the file are read; absent until the first line was asked for, or a view (`textView`) shows the text. A file over
   * 2 MiB that has only ASCII up to there is `utf-8`, also when letters of another encoding come later. They are read right.
   * Once the user chose another one in a view, it is that one, and `lines` reads in it.
   */
  readonly encoding: TextEncoding | undefined;
  /** The size of the file in bytes, when it is known. */
  readonly size: number | undefined;
  /** Only a view finds it out, as the three below: fdash guessed the encoding from the letters, and nobody chose it. It may be wrong. */
  readonly isEncodingGuessed: boolean;
  /** It looks like no text at all. */
  readonly isBinary: boolean;
  /** Some of the bytes near what the view shows are no text in this encoding. */
  readonly hasBroken: boolean;
  /** The view has loaded all of it, so what is typed is searched by itself. */
  readonly isSmall: boolean;
  /**
   * The lines one after another, for a file however large; one line has to fit into memory. Bytes that are no text are
   * U+FFFD. A line break at the end of the file begins no further line. Each call reads the file anew.
   */
  lines(): AsyncIterable<NumberedLine>;
}

/** A text that the plugin made itself, to show it in a view. */
export interface OwnText extends Text {
  /** Puts another text in its place, at most 256 KiB. */
  readonly set: (text: string) => void;
}

/** What a view has of its text. */
export interface ShownText {
  readonly source: () => ScreenTextSource;
  /** What a view found out about it. */
  readonly hear: (news: ScreenTextNews) => void;
}
const shown = new WeakMap<Text, ShownText>();
export function shownText(text: Text): ShownText {
  const found = shown.get(text);
  if (found !== undefined) return found;
  throw pluginError(
    "invalidInput",
    "textView takes the text of a file that the screen opened, or an own text",
  );
}

const ENCODINGS: Readonly<Record<pluginRuntime.TextEncoding, TextEncoding>> = {
  utf8: "utf-8",
  windows1250: "windows-1250",
  iso88592: "iso-8859-2",
  windows1252: "windows-1252",
  utf16le: "utf-16le",
  utf16be: "utf-16be",
};
const RUNTIME_ENCODINGS = Object.fromEntries(
  Object.entries(ENCODINGS).map(([runtime, encoding]) => [encoding, runtime]),
) as Readonly<Record<TextEncoding, pluginRuntime.TextEncoding>>;
const LINE_FEED = 0x0a;
const CARRIAGE_RETURN = 0x0d;

/**
 * The text of a file that fdash opened, in a task, an operation, an archive, a rendition or an open screen. It asks fdash nothing yet.
 * Or a text of the plugin's own, at most 256 KiB, for a view. With an `encoding` the file is read in it, whatever its bytes say; in a view
 * the user may still choose another one.
 */
export function openText(file: OpenFile, options?: { readonly encoding?: TextEncoding | undefined }): Text;
export function openText(text: string): OwnText;
export function openText(
  from: OpenFile | string,
  { encoding }: { readonly encoding?: TextEncoding | undefined } = {},
): Text | OwnText {
  if (typeof from === "string") return ownText(from);
  if (encoding !== undefined) checkEncoding(encoding);
  const source = sourceOf(from);
  const read = (news: ScreenTextNews | undefined) => {
    const heard = news?.hasChosenEncoding === true ? news.encoding : undefined;
    // A view knows what the user chose, which may be none.
    const chosen = news === undefined ? encoding : heard;
    return textBytesOf(from, chosen && RUNTIME_ENCODINGS[chosen]);
  };
  return textFrom(
    { size: (told) => told ?? from.size, read },
    source && (() => ({ ...source(), ...(encoding === undefined ? {} : { encoding }) })),
  ).text;
}

/** JavaScript lets any name through. */
function checkEncoding(encoding: string): void {
  if (Object.hasOwn(RUNTIME_ENCODINGS, encoding)) return;
  const known = Object.keys(RUNTIME_ENCODINGS).join(", ");
  throw new RangeError(`openText knows no encoding "${encoding}", only ${known}`);
}

function ownText(beginning: string): OwnText {
  let value = checked(beginning);
  const { text, forget } = textFrom(
    {
      size: () => utf8Length(value),
      read: async () => ({ encoding: "utf8", utf8: once(utf8Bytes(value)) }),
    },
    () => ({ from: "own", text: value }),
  );
  return Object.assign(text, {
    set: (next: string) => {
      value = checked(next);
      forget();
    },
  });
}

function checked(text: string): string {
  if (utf8Length(text) <= SCREEN_LIMITS.ownTextBytes) return text;
  throw new RangeError(`A text of the plugin's own has at most ${SCREEN_LIMITS.ownTextBytes / 1024} KiB`);
}

async function* once(bytes: Uint8Array): AsyncIterable<Uint8Array> {
  yield bytes;
}

/** Where the bytes of a text are from. */
interface Origin {
  /** `told`: the size that a view told last. */
  readonly size: (told: number | undefined) => number | undefined;
  /** `news`: what a view told last. */
  readonly read: (news: ScreenTextNews | undefined) => Promise<ReadText>;
}

function textFrom(origin: Origin, source: ShownText["source"] | undefined) {
  let news: ScreenTextNews | undefined;
  let encoding: TextEncoding | undefined;
  const text: Text = {
    get encoding() {
      return encoding;
    },
    get size() {
      return origin.size(news?.size);
    },
    get isBinary() {
      return news?.isBinary === true;
    },
    get isEncodingGuessed() {
      return news?.hasGuessedEncoding === true;
    },
    get hasBroken() {
      return news?.hasBroken === true;
    },
    get isSmall() {
      return news?.isSmall === true;
    },
    async *lines() {
      const read = await origin.read(news);
      encoding = ENCODINGS[read.encoding];
      yield* linesOf(read.utf8);
    },
  };
  const hear = (now: ScreenTextNews) => {
    news = now;
    encoding = now.encoding;
  };
  if (source !== undefined) shown.set(text, { source, hear });
  /** What a view told of it holds no more. */
  const forget = () => {
    news = undefined;
  };
  return { text, forget };
}

async function* linesOf(utf8: AsyncIterable<Uint8Array>): AsyncIterable<NumberedLine> {
  let number = 0;
  let begun: Uint8Array[] = [];
  for await (const chunk of utf8) {
    let from = 0;
    for (let at = chunk.indexOf(LINE_FEED); at >= 0; at = chunk.indexOf(LINE_FEED, from)) {
      number += 1;
      yield { number, text: lineOf([...begun, chunk.subarray(from, at)]) };
      begun = [];
      from = at + 1;
    }
    if (from < chunk.length) begun.push(chunk.subarray(from));
  }
  if (begun.length > 0) yield { number: number + 1, text: utf8Text(concatBytes(begun)) };
}

/** The line of these bytes, which a line feed follows. */
function lineOf(parts: readonly Uint8Array[]): string {
  const bytes = concatBytes(parts);
  return utf8Text(bytes.at(-1) === CARRIAGE_RETURN ? bytes.subarray(0, -1) : bytes);
}
