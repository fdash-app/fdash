/**
 * The browser as the judge of widths, for the shared text logic. Letters of Europe are one column of its font, which is
 * measured once for each. Lines with any other character (joined ones, emoji, another width, Chinese or Korean with rules
 * of their own for the ends of rows) are laid out by the browser itself, which then says where it broke them.
 */

import type { TextMeasure } from "./text-logic.ts";

/** Characters that look the same beside any other one, and end a row only as letters do. */
const ALONE = /^[\p{Script=Latin}\p{Script=Greek}\p{Script=Cyrillic}\p{Script=Common}]$/u;
/** They join with their neighbours, or a row may end beside them. */
const JOINS = /^[\p{P}\p{Z}\p{M}\p{Cf}\p{Extended_Pictographic}\p{Emoji_Modifier}\p{Regional_Indicator}\p{Cs}\p{Co}\p{Cn}]$/u;

const CLOSE_ENOUGH = 0.01;

export class PageMeasure implements TextMeasure {
  #place: HTMLElement;
  readonly #canvas: CanvasRenderingContext2D | null;
  /** The width of a column and the height of a row, in pixels. */
  column = 8;
  row = 16;
  /** What the view is wider than its whole columns, in pixels. */
  spare = 0;
  /** Whether every ASCII character has the same width: else nothing can be counted. */
  isEven = true;
  /** How often and how long the browser was asked to lay lines out. */
  readonly asked = { lines: 0, milliseconds: 0 };

  /** `place` is an unseen element with the text's font and `white-space`, in the document. */
  constructor(place: HTMLElement) {
    this.#place = place;
    this.#canvas = place.ownerDocument.createElement("canvas").getContext("2d");
    this.fontChanged();
  }

  /** Another place in the document, as the text is drawn anew. Answers whether its font is another one. */
  moveTo(place: HTMLElement): boolean {
    this.#place = place;
    return this.fontChanged();
  }

  /** Measures the font again, and answers whether it is another one. */
  fontChanged(): boolean {
    const { fontStyle, fontWeight, fontSize, fontFamily, lineHeight } = getComputedStyle(this.#place);
    const canvas = this.#canvas;
    const before = `${canvas?.font ?? ""} ${String(this.column)} ${String(this.row)}`;
    if (canvas !== null) canvas.font = `${fontStyle} ${fontWeight} ${fontSize} ${fontFamily}`;
    this.column = this.#widthOf("0".repeat(100)) / 100 || 8;
    this.row = Number.parseFloat(lineHeight) || 16;
    const ascii = Array.from({ length: 95 }, (_, index) => String.fromCharCode(32 + index));
    this.isEven = ascii.every((character) => this.#isColumn(character));
    return before !== `${canvas?.font ?? ""} ${String(this.column)} ${String(this.row)}`;
  }

  #widthOf(text: string): number {
    return this.#canvas?.measureText(text).width ?? 0;
  }

  #isColumn(text: string): boolean {
    return Math.abs(this.#widthOf(text) / this.column - 1) <= CLOSE_ENOUGH;
  }

  columnsOf(character: number): number {
    const text = String.fromCodePoint(character);
    return ALONE.test(text) && !JOINS.test(text) && this.#isColumn(text) ? 1 : -1;
  }

  breakLines(lines: readonly string[], columns: number): readonly (readonly number[])[] {
    const begun = performance.now();
    const place = this.#place;
    place.style.setProperty("--measured", `${String(columns * this.column + this.spare)}px`);
    const document = place.ownerDocument;
    const drawn = lines.map((line) => {
      const element = document.createElement("div");
      element.className = "w-(--measured)";
      element.append(line);
      return element;
    });
    place.replaceChildren(...drawn);
    const breaks = drawn.map((element, index) => this.#breaksOf(element, lines[index] ?? "", columns));
    place.replaceChildren();
    this.asked.lines += lines.length;
    this.asked.milliseconds += performance.now() - begun;
    return breaks;
  }

  /** The characters at which the rows behind the first one begin. */
  #breaksOf(element: HTMLElement, line: string, columns: number): number[] {
    const text = element.firstChild;
    const { top, left, height } = element.getBoundingClientRect();
    const rows = Math.round(height / this.row);
    if (text === null || rows <= 1) return [];
    const range = element.ownerDocument.createRange();
    /** The row a character is in, and how many columns are before it there. */
    const placeOf = (unit: number) => {
      range.setStart(text, unit);
      range.setEnd(text, unit + 1);
      const box = range.getClientRects()[0] ?? range.getBoundingClientRect();
      return {
        row: Math.floor((box.top + box.height / 2 - top) / this.row),
        columns: Math.max(1, Math.round((box.left - left) / this.column)),
      };
    };
    const breaks: number[] = [];
    let [from, counted, characters] = [0, 0, 0];
    for (let row = 1; row < rows; row++) {
      let [low, high] = [from, line.length];
      // The first guess is a full row; a place in the next row then says how far its beginning is.
      let guess = from + columns;
      for (let tries = 0; low < high; tries++) {
        const at = tries > 4 ? (low + high) >> 1 : Math.min(high - 1, Math.max(low, guess));
        const place = placeOf(at);
        if (place.row < row) {
          low = at + 1;
          guess = low;
        } else {
          high = at;
          guess = at - (place.row === row ? place.columns : 1);
        }
      }
      if (low >= line.length) break;
      // Never within a character of two units.
      if (/[\uDC00-\uDFFF]/.test(line.charAt(low))) low--;
      characters += [...line.slice(counted, low)].length;
      counted = low;
      if (characters > (breaks.at(-1) ?? 0)) breaks.push(characters);
      from = low;
    }
    return breaks;
  }
}
