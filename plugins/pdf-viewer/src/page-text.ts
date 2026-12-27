/** The text of a page as one string to be searched, and the way back from a place in it to the pieces it is made of. */

/** A piece of text as pdf.js finds it: a part of a line, a line, or an end of one alone. */
export interface TextPiece {
  readonly str: string;
  readonly hasEOL: boolean;
}

/** A place in the string of a page. */
export interface TextSpan {
  readonly at: number;
  readonly length: number;
}

/** A part of one piece. */
export interface PiecePart {
  readonly piece: number;
  readonly from: number;
  readonly to: number;
}

/** Pieces of one line follow each other as they are (pdf.js puts the spaces between them), lines with a line end. */
export function joinPieces(pieces: readonly TextPiece[]): string {
  return pieces.map(({ str, hasEOL }) => (hasEOL ? `${str}\n` : str)).join("");
}

/** Where the text of a span is; `spans` in the order of the text. */
export function partsOf(pieces: readonly TextPiece[], spans: readonly TextSpan[]): PiecePart[][] {
  const found: PiecePart[][] = [];
  let piece = 0;
  /** Where the piece begins. */
  let start = 0;
  for (const { at, length } of spans) {
    const end = at + length;
    const parts: PiecePart[] = [];
    for (let current = pieces[piece]; current !== undefined; current = pieces[piece]) {
      const [from, to] = [Math.max(at - start, 0), Math.min(end - start, current.str.length)];
      if (from < to) parts.push({ piece, from, to });
      const next = start + current.str.length + (current.hasEOL ? 1 : 0);
      // The next span may begin in the same piece.
      if (next >= end) break;
      start = next;
      piece += 1;
    }
    found.push(parts);
  }
  return found;
}
