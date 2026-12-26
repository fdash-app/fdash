/** Searching a document: page after page, without holding up the page. Which match is the current one, and what is said about it. */

import { expressionOf, matchesIn, type Query } from "./find-text.ts";
import type { TextSpan } from "./page-text.ts";

/** A match, by its page (from 0) and its place in the text of that. */
export interface FoundMatch extends TextSpan {
  readonly page: number;
}

/** The document as far as the search needs it. */
export interface SearchedDocument {
  readonly pages: number;
  /** The text of a page, `undefined` when it cannot be read; the first time it takes a while. */
  readonly textOf: (page: number) => Promise<string | undefined>;
  /** The page the reader is at, where the first search of a query starts. */
  readonly place: () => number;
  /** Brings a match into view. */
  readonly show: (match: FoundMatch) => Promise<unknown>;
  /** Awaited before each page: lets the browser do something else when the work went on for long. */
  readonly step: () => Promise<unknown>;
  readonly now: () => number;
}

const NONE: Query = { query: "", matchCase: false };
/** How often the growing count is said. */
const SAID_MS = 250;
const FAILED = "The search failed";
const numberFormat = new Intl.NumberFormat();

export class DocumentSearch {
  readonly #searched: SearchedDocument;
  #query = NONE;
  #expression: RegExp | undefined;
  #current: FoundMatch | undefined;
  /** The current match of the query before. */
  #last: FoundMatch | undefined;
  /** How many matches the pages have that were counted, from the first on. */
  #counts: number[] = [];
  /** Pages that cannot be read; they are searched as empty ones. */
  readonly #unread = new Set<number>();
  /** The number of the current match among those of its page. */
  #inPage = 0;
  /** The reader stopped the counting; not counted again for this query. */
  #isUncounted = false;
  #finding: AbortController | undefined;
  #counting: AbortController | undefined;
  #outcome = "";
  /** Called when the current match or what is said changed. */
  onChanged: () => void = () => undefined;

  constructor(searched: SearchedDocument) {
    this.#searched = searched;
  }

  get query(): Query {
    return this.#query;
  }

  get expression(): RegExp | undefined {
    return this.#expression;
  }

  get current(): FoundMatch | undefined {
    return this.#current;
  }

  get outcome(): string {
    return this.#outcome;
  }

  get isBusy(): boolean {
    return this.#finding !== undefined || this.#counting !== undefined;
  }

  /** Nothing is searched any more. */
  clear(): void {
    this.reset(NONE);
    this.#last = undefined;
  }

  /** Another query: what was found of the last one is forgotten. */
  reset(query: Query): void {
    this.#end();
    this.#query = query;
    this.#expression = expressionOf(query);
    this.#last = this.#current ?? this.#last;
    this.#current = undefined;
    this.#counts = [];
    this.#isUncounted = false;
    this.#say("");
  }

  /** Ends what is going on; what was found stays. */
  stop(): void {
    if (!this.isBusy) return;
    const wasFinding = this.#finding !== undefined;
    this.#end();
    this.#isUncounted = !wasFinding;
    this.#say(wasFinding ? "Stopped" : "Found, not counted");
  }

  /** Goes to the next match, or the previous one; around the ends of the document. */
  async find(back = false): Promise<void> {
    const expression = this.#expression;
    if (expression === undefined) return;
    this.#finding?.abort();
    const finding = new AbortController();
    this.#finding = finding;
    this.onChanged();
    try {
      const match = await this.#nextMatch(expression, back, finding.signal);
      if (finding.signal.aborted) return;
      this.#finding = undefined;
      this.#current = match;
      if (match === undefined) {
        const hasText = await this.#hasText();
        if (this.#expression === expression)
          this.#sayOfAll(hasText ? "Not found" : "This document has no text to search");
        return;
      }
      this.#sayNumber();
      await this.#searched.show(match);
      // The reader may search for something else by now.
      if (this.#expression === expression) await this.#count(expression);
    } catch {
      if (finding.signal.aborted || this.#expression !== expression) return;
      this.#finding = undefined;
      this.#say(FAILED);
    }
  }

  async #nextMatch(expression: RegExp, back: boolean, signal: AbortSignal): Promise<FoundMatch | undefined> {
    const { pages } = this.#searched;
    const from = this.#from(back);
    // The page it starts on comes twice: first what lies in the direction, at last the rest.
    for (let step = 0; step <= pages; step += 1) {
      const page = (from.page + (back ? -step : step) + pages) % pages;
      const matches = matchesIn(await this.#read(page, signal), expression);
      if (signal.aborted) return undefined;
      let index = back ? matches.length - 1 : 0;
      if (step === 0)
        index = back
          ? matches.findLastIndex(({ at }) => at < from.at)
          : matches.findIndex(({ at }) => at >= from.at);
      const match = matches[index];
      if (match === undefined) continue;
      this.#inPage = index;
      return { page, ...match };
    }
    return undefined;
  }

  /** Where the search starts: at the current match, at that of the last query, or at the page in view. */
  #from(back: boolean): { readonly page: number; readonly at: number } {
    const current = this.#current;
    if (current !== undefined) return { page: current.page, at: current.at + (back ? 0 : 1) };
    const page = this.#searched.place();
    return { page, at: this.#last?.page === page ? this.#last.at : 0 };
  }

  async #read(page: number, signal: AbortSignal): Promise<string> {
    await this.#searched.step();
    if (signal.aborted) return "";
    const text = await this.#searched.textOf(page);
    if (text === undefined) this.#unread.add(page);
    return text ?? "";
  }

  /** Counts the matches of the whole document once. */
  async #count(expression: RegExp): Promise<void> {
    const { pages, now } = this.#searched;
    if (this.#counting !== undefined || this.#counts.length === pages || this.#isUncounted) return;
    const counting = new AbortController();
    this.#counting = counting;
    const { signal } = counting;
    let said = now();
    this.onChanged();
    try {
      for (let page = this.#counts.length; page < pages; page += 1) {
        const text = await this.#read(page, signal);
        if (signal.aborted) return;
        this.#counts.push(matchesIn(text, expression).length);
        if (now() - said < SAID_MS || this.#finding !== undefined) continue;
        said = now();
        this.#sayNumber();
      }
      this.#counting = undefined;
      if (this.#finding === undefined) this.#sayNumber();
    } catch {
      if (signal.aborted) return;
      this.#counting = undefined;
      this.#say(FAILED);
    }
  }

  #sayNumber(): void {
    const current = this.#current;
    const all = sum(this.#counts);
    if (this.#isUncounted) this.#say("Found, not counted");
    else if (current === undefined || this.#counts.length === 0) this.#say("Found");
    else if (this.#counts.length < this.#searched.pages)
      this.#say(`${numberFormat.format(all)} found so far`);
    else {
      const number = sum(this.#counts.slice(0, current.page)) + this.#inPage + 1;
      this.#sayOfAll(`${numberFormat.format(number)} of ${numberFormat.format(all)}`);
    }
  }

  /** Asked when every page was read. */
  async #hasText(): Promise<boolean> {
    for (let page = 0; page < this.#searched.pages; page += 1)
      if ((await this.#searched.textOf(page))?.trim()) return true;
    return false;
  }

  /** Says what holds for the whole document, but for the pages that could not be read. */
  #sayOfAll(outcome: string): void {
    const { size } = this.#unread;
    const pages = size === 1 ? "1 page" : `${numberFormat.format(size)} pages`;
    this.#say(size === 0 ? outcome : `${outcome}, ${pages} could not be read`);
  }

  #end(): void {
    this.#finding?.abort();
    this.#counting?.abort();
    this.#finding = undefined;
    this.#counting = undefined;
  }

  #say(outcome: string): void {
    this.#outcome = outcome;
    this.onChanged();
  }
}

const sum = (counts: readonly number[]) => counts.reduce((all, count) => all + count, 0);
