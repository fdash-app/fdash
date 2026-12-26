/**
 * The browser as the judge of widths, for the shared text logic. Most characters are one or two columns of its font, which is
 * measured once for each. Lines with any other one (joined characters, emoji, fonts with a width of their own) are laid
 * out by the browser itself, which then says where it broke them.
 */

import type { TextMeasure } from "./text-logic.ts";

/** Characters that look the same beside any other one. */
const ALONE =
  /^[\p{Script=Latin}\p{Script=Greek}\p{Script=Cyrillic}\p{Script=Han}\p{Script=Hiragana}\p{Script=Katakana}\p{Script=Hangul}\p{Script=Common}]$/u;
const JOINS = /^[\p{M}\p{Cf}\p{Extended_Pictographic}\p{Emoji_Modifier}\p{Regional_Indicator}\p{Cs}\p{Co}\p{Cn}]$/u;
/** Old Hangul letters join into syllables. */
const isJamo = (character: number) => character >= 0x1100 && character <= 0x11ff;

const CLOSE_ENOUGH = 0.01;

export class PageMeasure implements TextMeasure {
  #place: HTMLElement;
  readonly #canvas: CanvasRenderingContext2D | null;
  /** The width of a column and the height of a row, in pixels. */
  column = 8;
  row = 16;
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
    this.isEven = ascii.every((character) => this.#columns(character) === 1);
    return before !== `${canvas?.font ?? ""} ${String(this.column)} ${String(this.row)}`;
  }

  #widthOf(text: string): number {
    return this.#canvas?.measureText(text).width ?? 0;
  }

  #columns(text: string): number {
    const columns = this.#widthOf(text) / this.column;
    const whole = Math.round(columns);
    return (whole === 1 || whole === 2) && Math.abs(columns - whole) <= CLOSE_ENOUGH * whole ? whole : -1;
  }

  columnsOf(character: number): number {
    const text = String.fromCodePoint(character);
    if (!ALONE.test(text) || JOINS.test(text) || isJamo(character)) return -1;
    return this.#columns(text);
  }

  breakLines(lines: readonly string[], columns: number): readonly (readonly number[])[] {
    const begun = performance.now();
    const place = this.#place;
    place.style.setProperty("--measured", `${String(columns * this.column)}px`);
    const document = place.ownerDocument;
    const drawn = lines.map((line) => {
      const element = document.createElement("div");
      element.className = "w-(--measured)";
      element.append(line);
      return element;
    });
    place.replaceChildren(...drawn);
    const breaks = drawn.map((element, index) => this.#breaksOf(element, lines[index] ?? ""));
    place.replaceChildren();
    this.asked.lines += lines.length;
    this.asked.milliseconds += performance.now() - begun;
    return breaks;
  }

  /** The characters at which the rows behind the first one begin. */
  #breaksOf(element: HTMLElement, line: string): number[] {
    const text = element.firstChild;
    const { top, height } = element.getBoundingClientRect();
    const rows = Math.round(height / this.row);
    if (text === null || rows <= 1) return [];
    const range = element.ownerDocument.createRange();
    const rowOf = (unit: number) => {
      range.setStart(text, unit);
      range.setEnd(text, unit + 1);
      const box = range.getClientRects()[0] ?? range.getBoundingClientRect();
      return Math.floor((box.top + box.height / 2 - top) / this.row);
    };
    const breaks: number[] = [];
    let [from, counted, characters] = [0, 0, 0];
    for (let row = 1; row < rows; row++) {
      let [low, high] = [from, line.length];
      while (low < high) {
        const middle = (low + high) >> 1;
        if (rowOf(middle) < row) low = middle + 1;
        else high = middle;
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
