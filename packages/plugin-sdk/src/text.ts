import type { pluginRuntime } from "@fdash-app/contracts";
import { type OpenFile, textBytesOf } from "./open-file.ts";
import type { TextEncoding } from "./text-scans.ts";
import { concatBytes, utf8Text } from "./utf8.ts";

/** A line of a text, without its line break (`\n` or `\r\n`). */
export interface NumberedLine {
  /** The first line is 1, as in the text viewer. */
  readonly number: number;
  readonly text: string;
}

/** The text of a file. fdash finds out its encoding and decodes it, as the text viewer does (plugin API 0.6.3). */
export interface Text {
  /**
   * How the bytes of the file are read; absent until the first line was asked for. A file over 2 MiB that has only ASCII up to
   * there is `utf-8`, also when letters of Windows-1252 come later. They are read right.
   */
  readonly encoding: TextEncoding | undefined;
  /** The size of the file in bytes, when it is known. */
  readonly size: number | undefined;
  /**
   * The lines one after another, for a file however large; one line has to fit into memory. Bytes that are no text are
   * U+FFFD. A line break at the end of the file begins no further line. Each call reads the file anew.
   */
  lines(): AsyncIterable<NumberedLine>;
}

const ENCODINGS: Readonly<Record<pluginRuntime.TextEncoding, TextEncoding>> = {
  utf8: "utf-8",
  windows1252: "windows-1252",
  utf16le: "utf-16le",
  utf16be: "utf-16be",
};
const LINE_FEED = 0x0a;
const CARRIAGE_RETURN = 0x0d;

/** The text of a file that fdash opened, in a task, an operation, an archive, a rendition or an open screen. It asks fdash nothing yet. */
export function openText(file: OpenFile): Text {
  let encoding: TextEncoding | undefined;
  return {
    get encoding() {
      return encoding;
    },
    size: file.size,
    async *lines() {
      const read = await textBytesOf(file);
      encoding = ENCODINGS[read.encoding];
      let number = 0;
      let begun: Uint8Array[] = [];
      for await (const chunk of read.utf8) {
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
    },
  };
}

/** The line of these bytes, which a line feed follows. */
function lineOf(parts: readonly Uint8Array[]): string {
  const bytes = concatBytes(parts);
  return utf8Text(bytes.at(-1) === CARRIAGE_RETURN ? bytes.subarray(0, -1) : bytes);
}
