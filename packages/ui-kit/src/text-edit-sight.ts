/** Which lines of a text area are in sight. The whole text is never looked at for it, as that takes long and is done at each letter. */
import { placeOfLetter } from "./text-edit-place.ts";

/** A part of the text around what is in sight. */
export interface TextInSight extends LettersFromTo {
  /** A letter in it whose place is known, so that a copy of the part can be laid over the area. */
  readonly letter: number;
  /** How far the row of the letter is below the top of the text, in pixels. */
  readonly top: number;
  /** The browser did not say what is in sight: it is what is around the cursor. */
  readonly isGuess: boolean;
  /** Without wrap only a piece of each very long line is near what is in sight: what is in none of these is not to be marked. */
  readonly pieces?: readonly LettersFromTo[];
}

interface LettersFromTo {
  readonly from: number;
  readonly to: number;
}

/** So many letters before and after what is in sight belong to the part, so that not each step of scrolling needs another one. */
const BEYOND = 2_000;
/** A line that begins further away than this is not taken from its start but from the start of a row. */
const MOST_OF_LINE = 6_000;

/** The letter at a place on the screen; `undefined` when something else covers it or the browser cannot tell. */
function letterAt(area: HTMLTextAreaElement, x: number, y: number): number | undefined {
  const page = area.ownerDocument;
  if (typeof page.caretPositionFromPoint !== "function") return undefined;
  const place = page.caretPositionFromPoint(x, y);
  return place?.offsetNode === area ? place.offset : undefined;
}

/** Where the browser does not say what is in sight, what is around the cursor is taken for it: it is there after each step and letter. */
export function textInSight(area: HTMLTextAreaElement): TextInSight | undefined {
  const text = area.value;
  const style = area.ownerDocument.defaultView?.getComputedStyle(area);
  const row = Number.parseFloat(style?.lineHeight ?? "");
  const [above, before] = [style?.paddingTop, style?.paddingLeft].map((size) =>
    Number.parseFloat(size ?? ""),
  );
  if (above === undefined || before === undefined) return undefined;
  const { left, top } = area.getBoundingClientRect();
  const isWrapped = area.wrap !== "off";
  const inRow = (number: number) => top + above + (number + 0.5) * row - area.scrollTop;
  // The first row of which more than half is in sight.
  const first = Math.max(0, Math.round((area.scrollTop - above) / row));
  const last = Math.floor((area.scrollTop + area.clientHeight - above) / row - 0.5);
  let letter = letterAt(area, left + before + 1, inRow(first));
  let place = above + first * row;
  const isGuess = letter === undefined;
  if (letter === undefined) {
    letter = area.selectionStart;
    place = placeOfLetter(area, letter).top;
  }
  const end = letterAt(area, left + area.clientWidth - before - 1, inRow(last)) ?? letter + BEYOND;
  const lineStart = text.lastIndexOf("\n", Math.max(letter - BEYOND, 0) - 1) + 1;
  // Rows are the same from the start of a line, and from the start of a row.
  const from = isWrapped && letter - lineStart > MOST_OF_LINE ? letter : lineStart;
  const lineEnd = text.indexOf("\n", end + BEYOND);
  const wholeLine = lineEnd === -1 ? text.length : lineEnd;
  const to = isWrapped ? Math.min(wholeLine, end + MOST_OF_LINE) : wholeLine;
  const part = { from, to, letter, top: place, isGuess };
  if (isWrapped || isGuess) return part;
  const pieces = piecesOfLines(text, part, (line) => {
    const y = inRow(first + line);
    const [start, end] = [left + before + 1, left + area.clientWidth - before - 1].map((x) =>
      letterAt(area, x, y),
    );
    return start === undefined || end === undefined ? undefined : { from: start - BEYOND, to: end + BEYOND };
  });
  return pieces === undefined ? part : { ...part, pieces };
}

/** `undefined` when no line is very long. `inSight`: the letters in sight of a line, counted from that of `letter`. */
function piecesOfLines(
  text: string,
  { from, to, letter }: TextInSight,
  inSight: (line: number) => LettersFromTo | undefined,
): readonly LettersFromTo[] | undefined {
  const lines: LettersFromTo[] = [];
  let ofLetter = 0;
  for (let start = from; start <= to; ) {
    const next = text.indexOf("\n", start);
    const end = next === -1 || next > to ? to : next;
    if (start <= letter) ofLetter = lines.length;
    lines.push({ from: start, to: end });
    start = end + 1;
  }
  if (lines.every((line) => line.to - line.from <= MOST_OF_LINE)) return undefined;
  return lines.flatMap((line, at) => {
    if (line.to - line.from <= MOST_OF_LINE) return [line];
    const seen = inSight(at - ofLetter);
    if (seen === undefined || seen.to < line.from || seen.from > line.to) return [];
    return [{ from: Math.max(line.from, seen.from), to: Math.min(line.to, seen.to) }];
  });
}
