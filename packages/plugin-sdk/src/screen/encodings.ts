import type { ScreenTextEncoding } from "@fdash-app/contracts";
import type { TextEncoding } from "../text-scans.ts";

const NAMES: Readonly<Record<TextEncoding, string>> = {
  "utf-8": "UTF-8",
  "windows-1250": "Windows-1250",
  "iso-8859-2": "ISO-8859-2",
  "windows-1252": "Windows-1252",
  "utf-16le": "UTF-16 LE",
  "utf-16be": "UTF-16 BE",
};

/** What an encoding is called: "UTF-8". */
export const encodingName = (encoding: TextEncoding): string => NAMES[encoding];

/**
 * What a text can be read in, for a `ui.select`; what is chosen goes to `encoding` of `ui.textView`. `automatic`, which fdash finds out,
 * comes first, under the name given here.
 */
export const encodings = (automatic = "Automatic"): Readonly<Record<ScreenTextEncoding, string>> => ({
  automatic,
  ...NAMES,
});

export const isEncoding = (value: unknown): value is ScreenTextEncoding =>
  value === "automatic" || (typeof value === "string" && Object.hasOwn(NAMES, value));
