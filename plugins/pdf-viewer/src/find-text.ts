/** Which places in the text of a page a query means. */

import type { TextSpan } from "./page-text.ts";

export interface Query {
  readonly query: string;
  readonly matchCase: boolean;
}

/** Characters that are typed one way and printed in several. */
const PRINTED: Readonly<Record<string, string>> = {
  "'": "['\u2018\u2019\u201a\u201b]",
  '"': '["\u201c\u201d\u201e\u201f]',
  "-": "[-\u00ad\u2010\u2011]",
};

/** A word that is broken at the end of a line: the hyphen that is only there. */
const BROKEN = `(?:${PRINTED["-"] ?? ""} ?\\n)?`;
const LETTER = /^\p{L}$/u;

/**
 * The query as an expression over the text of `joinPieces`. A space also means the end of a line, and a word broken by a hyphen at
 * the end of a line is found whole. Case is ignored by the simple case folding of Unicode, as fdash does it in a text file; an
 * accent never is.
 */
export function expressionOf({ query, matchCase }: Query): RegExp | undefined {
  if (query.trim() === "") return undefined;
  const signs = [...query.normalize("NFC").replaceAll(/\s+/g, " ")];
  const source = signs.map((sign, index) => {
    if (sign === " ") return "\\s+";
    const next = signs[index + 1] ?? "";
    if (LETTER.test(sign) && LETTER.test(next)) return sign + BROKEN;
    // A hyphen of the word itself may be the last sign of a line.
    if (sign === "-" && next !== "" && next !== " ") return `${PRINTED[sign] ?? sign}\\n?`;
    return PRINTED[sign] ?? sign.replace(/[\\^$.*+?()[\]{}|/]/, "\\$&");
  });
  return new RegExp(source.join(""), matchCase ? "gu" : "giu");
}

export function matchesIn(text: string, expression: RegExp): TextSpan[] {
  return Array.from(text.matchAll(expression), ({ index, 0: found }) => ({
    at: index,
    length: found.length,
  }));
}
