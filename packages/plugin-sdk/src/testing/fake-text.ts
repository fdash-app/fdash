import type { pluginRuntime } from "@fdash-app/contracts";
import { pluginError } from "../plugin-error.ts";
import { utf8Bytes, utf8Text } from "../utf8.ts";

interface FakeText {
  readonly encoding: pluginRuntime.TextEncoding;
  readonly utf8: Uint8Array;
}

/**
 * The text of a file as fdash decodes it, for what is certain: a byte order mark decides and is left out, and what is valid
 * UTF-8 is UTF-8. Any other file is refused, so that a test never passes with a text that fdash reads otherwise.
 */
export function decodedText(bytes: Uint8Array): FakeText {
  const [first, second, third] = bytes;
  if (first === 0xff && second === 0xfe)
    return { encoding: "utf16le", utf8: ofUtf16(bytes, { upper: 1, lower: 0 }) };
  if (first === 0xfe && second === 0xff)
    return { encoding: "utf16be", utf8: ofUtf16(bytes, { upper: 0, lower: 1 }) };
  const isMarked = first === 0xef && second === 0xbb && third === 0xbf;
  const utf8 = isMarked ? bytes.subarray(3) : bytes;
  // A broken byte becomes a character of three.
  if (utf8Bytes(utf8Text(utf8)).length === utf8.length) return { encoding: "utf8", utf8 };
  throw pluginError(
    "unsupported",
    "The test harness reads a text only in UTF-8, or in UTF-16 with a byte order mark; fdash also finds out other encodings",
  );
}

/** The text after the mark; of each two bytes one is the upper one. */
function ofUtf16(
  bytes: Uint8Array,
  { upper, lower }: { readonly upper: number; readonly lower: number },
): Uint8Array {
  const units: string[] = [];
  for (let at = 2; at + 1 < bytes.length; at += 2)
    units.push(String.fromCharCode(((bytes[at + upper] ?? 0) << 8) | (bytes[at + lower] ?? 0)));
  if (bytes.length % 2 === 1) units.push("\ufffd");
  return utf8Bytes(units.join("").toWellFormed());
}
