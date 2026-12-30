/** Finds a text in one that is edited, which the page has whole. The match that is selected is the one that was found. */
import type { ScreenTextAct, ScreenTextSearch } from "@fdash-app/contracts";
import type { TextSelection } from "./ports.ts";

export interface SearchedText {
  readonly text: string;
  readonly matchCase?: true | undefined;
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
  /** The text that the matches are in. */
  #in: string | undefined;
  /** One was gone to since the search began. */
  #hasGone = false;

  /** Takes what is looked for; answers whether that is something else than before. */
  set(search: SearchedText | undefined): boolean {
    const before = this.#search;
    if (before?.text === search?.text && before?.matchCase === search?.matchCase) return false;
    this.#search = search;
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

  /** How it goes, for the plugin; `undefined` while nothing is looked for. */
  news(text: string, { from, to }: TextSelection): ScreenTextSearch | undefined {
    if (this.#search === undefined || this.#search.text === "") return undefined;
    if (!this.#hasGone) return { state: "waiting" };
    const matches = this.#all(text);
    if (matches.length === 0) return { state: "notFound" };
    const at = matches.findIndex((match) => match.from === from && match.to === to);
    return { state: "found", count: matches.length, ...(at < 0 ? {} : { number: at + 1 }) };
  }

  #all(text: string): readonly TextSelection[] {
    if (this.#in !== text) {
      this.#matches = this.#search === undefined ? [] : matchesIn(text, this.#search);
      this.#in = text;
    }
    return this.#matches;
  }
}
