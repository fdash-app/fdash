/** Finds a text in one that is edited, which the page has whole. The match that is selected is the one that was found. */
import type { ScreenTextAct, ScreenTextSearch } from "@fdash-app/contracts";
import type { TextSelection } from "./ports.ts";

export interface SearchedText {
  readonly text: string;
  readonly matchCase?: true | undefined;
  /** What a replacement puts in the place of a match; without it there is none. */
  readonly replacement?: string | undefined;
}

/** What is to be replaced: the parts of the text, what comes in each, and where the cursor is after that. */
export interface Replacement {
  /** For each part the unit it begins at and the one it ends before. */
  readonly places: readonly number[];
  readonly with: string;
  readonly caret: number;
  readonly count: number;
  /** How many units the text has then. */
  readonly length: number;
}

export interface TextFound {
  /** From the first on; they do not overlap. */
  readonly places: readonly TextSelection[];
  readonly current: TextSelection | undefined;
}

/** All matches, from the first on; they do not overlap. Case is ignored as in a text that is read. */
function matchesIn(text: string, { text: query, matchCase }: SearchedText): readonly TextSelection[] {
  if (query === "") return [];
  const plain = query.toWellFormed().replaceAll(/[\\^$.*+?()[\]{}|/]/g, String.raw`\$&`);
  const found = text.matchAll(new RegExp(plain, matchCase === true ? "gu" : "giu"));
  return Array.from(found, ({ index, 0: match }) => ({ from: index, to: index + match.length }));
}

/** The search in one text. */
export class TextSearch {
  #search: SearchedText | undefined;
  #matches: readonly TextSelection[] = [];
  #found: TextFound | undefined;
  /** The text that the matches are in. */
  #in: string | undefined;
  /** One was gone to since the search began. */
  #hasGone = false;

  /** Takes what is looked for; answers whether that is something else than before. */
  set(search: SearchedText | undefined): boolean {
    const before = this.#search;
    this.#search = search;
    if (before?.text === search?.text && before?.matchCase === search?.matchCase) return false;
    this.#in = undefined;
    this.#hasGone = false;
    return true;
  }

  /** Where an act goes; `undefined`: nowhere. */
  find(
    text: string,
    act: Extract<ScreenTextAct, { do: "findNext" | "findPrevious" | "findMatch" }>,
    { from, to }: TextSelection,
  ): TextSelection | undefined {
    const matches = this.#all(text);
    this.#hasGone = true;
    if (act.do === "findMatch") return matches[Math.min(act.number, matches.length) - 1];
    if (act.do === "findPrevious") return matches.findLast((match) => match.to <= from) ?? matches.at(-1);
    const isOne = matches.some((match) => match.from === from && match.to === to);
    const after = isOne ? to : from;
    return matches.find((match) => match.from >= after) ?? matches[0];
  }

  /**
   * The selected match, or all of them, with the replacement. `undefined`: there is no replacement, nothing is looked for, or the one
   * match is not selected.
   */
  replacement(
    text: string,
    which: "replace" | "replaceAll",
    selection: TextSelection,
  ): Replacement | undefined {
    const { replacement } = this.#search ?? {};
    if (replacement === undefined || this.#search?.text === "") return undefined;
    // The text has line feeds alone, and no half of a letter.
    const came = replacement.toWellFormed().replaceAll(/\r\n?/g, "\n");
    const isSelected = ({ from, to }: TextSelection) => from === selection.from && to === selection.to;
    const all = this.#all(text);
    const matches = which === "replaceAll" ? all : all.filter(isSelected);
    if (which === "replace" && matches.length === 0) return undefined;
    let caret = which === "replace" ? (matches[0]?.from ?? 0) + came.length : selection.to;
    let length = text.length;
    let shift = 0;
    for (const { from, to } of matches) {
      const grows = came.length - (to - from);
      length += grows;
      // The cursor stays where it was among the letters; inside a match it goes behind what came.
      if (which === "replaceAll" && to <= selection.to) shift += grows;
      else if (which === "replaceAll" && from < selection.to) shift += from + came.length - selection.to;
    }
    if (which === "replaceAll") caret += shift;
    const places = matches.flatMap(({ from, to }) => [from, to]);
    return { places, with: came, caret, count: matches.length, length };
  }

  /** How it goes, for the plugin; `undefined` while nothing is looked for. */
  news(text: string, { from, to }: TextSelection): ScreenTextSearch | undefined {
    if (this.#search === undefined || this.#search.text === "") return undefined;
    if (!this.#hasGone) return { state: "waiting" };
    const matches = this.#all(text);
    if (matches.length === 0) return { state: "notFound" };
    const at = matches.findIndex((match) => match.from === from && match.to === to);
    return { state: "found", count: matches.length, ...(at < 0 ? {} : { number: at + 1 }) };
  }

  /**
   * What is to be marked: all matches, and the one that is selected; `undefined` until one was gone to. The same object for as long as
   * it is the same, so that nothing is drawn again for it.
   */
  found(text: string, { from, to }: TextSelection): TextFound | undefined {
    if (!this.#hasGone) return undefined;
    const places = this.#all(text);
    if (places.length === 0) return undefined;
    const current = places.find((match) => match.from === from && match.to === to);
    if (this.#found?.places !== places || this.#found.current !== current) this.#found = { places, current };
    return this.#found;
  }

  #all(text: string): readonly TextSelection[] {
    if (this.#in !== text) {
      this.#matches = this.#search === undefined ? [] : matchesIn(text, this.#search);
      this.#in = text;
    }
    return this.#matches;
  }
}
