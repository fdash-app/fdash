/**
 * One text that is edited (ADR-0061): what the user does with it, and how it is. A letter waits for nothing here; what has to reach the
 * core is `KeptChanges`' work.
 */
import {
  CHANGED_TEXT_MAX_BYTES,
  type ChangedFileEventDto,
  type ScreenTextEditNews,
  type ScreenTextLine,
  type ScreenTextViewAct,
} from "@fdash-app/contracts";
import { type SearchedText, TextSearch } from "./find-in-text.ts";
import { KeptChanges } from "./kept-changes.ts";
import type { ChangedTextDeps, RescuedText, TextSelection, TextStage } from "./ports.ts";
import { TextInHand } from "./text-in-hand.ts";
import { actsOf, type NoticeAct, type TextNotice } from "./text-notice.ts";

export interface ChangedTextView {
  /** `tooLarge`, `readOnly`: it is only read, and not from here. */
  readonly state: "opening" | "failed" | "tooLarge" | "readOnly" | "watching" | "editing";
  readonly notice: TextNotice | undefined;
  readonly acts: readonly NoticeAct[];
  readonly news: ScreenTextEditNews | undefined;
  /** What is selected, while it is what the search found. */
  readonly found: TextSelection | undefined;
}

export class ChangedText {
  readonly #deps: ChangedTextDeps;
  readonly #hand: TextInHand;
  readonly #kept: KeptChanges;
  readonly #search = new TextSearch();
  readonly #listeners = new Set<() => void>();
  #stage: TextStage | undefined;
  /** What waits for the letters that are being composed. */
  #changing: (() => void)[] = [];
  #selection: TextSelection = { from: 0, to: 0 };
  /** What the last replacement of all did, until the text or the search is another one. */
  #replaced: number | "tooLong" | undefined;
  #isFirst = true;
  #view: ChangedTextView;

  constructor(deps: ChangedTextDeps) {
    this.#deps = deps;
    this.#hand = new TextInHand(deps.logic, deps.maxSteps);
    this.#kept = new KeptChanges(deps, this.#hand, {
      byItself: (change) => this.#byItself(change),
      selection: () => this.#selection,
      changed: () => this.#changed(),
    });
    this.#view = this.#viewNow();
    this.#kept.open();
  }

  readonly view = (): ChangedTextView => this.#view;

  readonly subscribe = (listener: () => void): (() => void) => {
    this.#listeners.add(listener);
    return () => this.#listeners.delete(listener);
  };

  get text(): string {
    return this.#hand.text;
  }

  get selection(): TextSelection {
    return this.#selection;
  }

  /** The byte of the text at which the cursor is. */
  get byte(): number {
    const { logic } = this.#deps;
    if (this.#hand.edited === undefined) return this.#deps.byte;
    return logic.byteOf(this.#selection.to);
  }

  /** The file has another text than this one. */
  get isUnsaved(): boolean {
    return this.#kept.isUnsaved;
  }

  /** The id of the kept file that this view changes. */
  get id(): string | undefined {
    return this.#kept.id;
  }

  /** What was typed would be lost with the page, whatever `leave` still sends. */
  get isAtRisk(): boolean {
    return this.#kept.isAtRisk;
  }

  /** The letters that `leave` would send. */
  get leaveLetters(): number {
    return this.#kept.leaveLetters;
  }

  /** The core has all that is unsaved. */
  get isKept(): boolean {
    return this.#kept.isKept;
  }

  /** What the text that is opened in the place of this one has to go on with. */
  get rescued(): RescuedText | undefined {
    return this.#kept.rescued;
  }

  /** Nothing can be done with it any more: what the core has of it is there when the file is opened again. */
  get isBroken(): boolean {
    return this.#kept.isBroken;
  }

  /** Something is still on its way to the core. */
  get isUnsent(): boolean {
    return !this.isKept || this.#hand.hasUnsent;
  }

  /** It is shown there now, until what this answers is called. */
  drawn(stage: TextStage): () => void {
    this.#stage = stage;
    return () => {
      if (this.#stage !== stage) return;
      this.#stage = undefined;
      for (const change of [...this.#changing]) change();
    };
  }

  typed(input: { readonly text: string; readonly caret: number; readonly composition?: number }): void {
    if (input.text === this.#hand.text) return;
    if (this.#kept.state !== "editing") {
      // It became one to read just now.
      void this.#byItself(() => this.#selection);
      return;
    }
    this.#selection = { from: input.caret, to: input.caret };
    this.#replaced = undefined;
    try {
      this.#hand.typed(input.text, input.caret, input.composition);
    } catch (error) {
      this.#kept.broke(error);
      return;
    }
    this.#kept.typed();
  }

  selected(selection: TextSelection): void {
    const { from, to } = this.#selection;
    if (from === selection.from && to === selection.to) return;
    this.#selection = selection;
    this.#changed();
  }

  /** What is looked for; the next match is selected when it changes, but for the first time. */
  search(search: SearchedText | undefined): void {
    const isFirst = this.#isFirst;
    this.#isFirst = false;
    if (!this.#search.set(search)) return;
    this.#replaced = undefined;
    if (!isFirst && search !== undefined && search.text !== "") this.#find({ do: "findNext" });
    else this.#changed();
  }

  /** Does what the plugin, a button or a key wants. Only a way to a line has an answer. */
  act(act: ScreenTextViewAct): ScreenTextLine | null {
    const { logic } = this.#deps;
    if (this.#hand.edited === undefined) return null;
    switch (act.do) {
      case "save":
        void this.save(act.directly === true);
        break;
      case "undo":
      case "redo":
      case "toUtf8":
        this.turn(act.do);
        break;
      case "replace":
      case "replaceAll":
        this.#replace(act.do);
        break;
      case "findNext":
      case "findPrevious":
      case "findMatch":
        this.#find(act);
        break;
      case "goTo":
        this.#goTo(logic.unitAt(act.byte));
        break;
      case "goToEnd":
        this.#goTo(this.text.length);
        break;
      case "goToLine": {
        const at = logic.startOfLine(act.line);
        this.#goTo(at);
        return { line: logic.placeOf(at).line, lines: logic.placeOf(this.text.length).line };
      }
      case "select":
        if (act.range === null) this.#goTo(this.#selection.to);
        else this.#goTo(logic.unitAt(act.range.from), logic.unitAt(act.range.to));
        break;
      case "stopSearch":
        break;
    }
    return null;
  }

  turn(what: "undo" | "redo" | "toUtf8"): void {
    void this.#byItself(() => {
      if (this.#kept.state !== "editing") return undefined;
      this.#replaced = undefined;
      const caret = this.#hand.turn(what);
      this.#kept.typed();
      return caret === undefined ? undefined : { from: caret, to: caret };
    });
  }

  /** Answers whether the file has all that was typed until now. */
  async save(directly: boolean): Promise<boolean> {
    return this.#kept.save(directly);
  }

  /** The text is that of the file again. */
  discard(): Promise<boolean> {
    return this.#kept.discard();
  }

  /** Answers whether the core has all that was typed until now. */
  keep(): Promise<boolean> {
    return this.#kept.flush();
  }

  /** The user chose what a notice offers. */
  answer(act: NoticeAct): void {
    if (act === "toUtf8") this.turn("toUtf8");
    else this.#kept.answer(act);
  }

  /** The user came back to the window or to the tab: the file may be another one. */
  lookAgain(): void {
    this.#kept.look();
  }

  heard(event: ChangedFileEventDto): void {
    this.#kept.heard(event);
  }

  /** The connection to the core is there again, and events may have been missed. */
  connected(): void {
    this.#kept.connected();
  }

  /** The page goes away now, and takes requests with so many letters. Answers how many it took. */
  leave(room: number): number {
    return this.#kept.leave(room);
  }

  /** Nobody shows it any more, and what is typed has been asked about. */
  end(): void {
    this.#kept.end();
    this.#listeners.clear();
  }

  #goTo(from: number, to = from): void {
    this.#selection = { from, to };
    this.#stage?.reveal(this.#selection);
    this.#changed();
  }

  /** As `typed`, a change that the user made, of which the cursor shows where. */
  #replace(which: "replace" | "replaceAll"): void {
    void this.#byItself(() => {
      if (this.#kept.state !== "editing") return undefined;
      this.#replaced = undefined;
      const found = this.#search.replacement(this.text, which, this.#selection);
      // No match is selected yet: the next one is, and nothing changes before the user saw it.
      if (found === undefined)
        return which === "replace"
          ? this.#search.find(this.text, { do: "findNext" }, this.#selection)
          : undefined;
      // More could be neither kept nor saved, and a little goes a long way with many matches.
      if (found.length > CHANGED_TEXT_MAX_BYTES && found.length > this.text.length) {
        this.#replaced = "tooLong";
        return undefined;
      }
      if (which === "replaceAll") this.#replaced = found.count;
      const caret = { from: found.caret, to: found.caret };
      if (found.places.length > 0) {
        try {
          this.#hand.replace(found.places, found.with);
        } catch (error) {
          this.#kept.broke(error);
          return undefined;
        }
        this.#kept.typed();
      }
      return which === "replace" ? (this.#search.find(this.text, { do: "findNext" }, caret) ?? caret) : caret;
    });
  }

  #find(act: Parameters<TextSearch["find"]>[1]): void {
    this.#replaced = undefined;
    const found = this.#search.find(this.text, act, this.#selection);
    if (found === undefined) this.#changed();
    else this.#goTo(found.from, found.to);
  }

  /** The text changes without the user typing. `change` answers where the cursor goes, if the text is another one. */
  #byItself(change: () => TextSelection | undefined): Promise<void> {
    const { promise, resolve, reject } = Promise.withResolvers<void>();
    const run = () => {
      if (!this.#changing.includes(run)) return;
      this.#changing = this.#changing.filter((one) => one !== run);
      try {
        const selection = change();
        if (selection !== undefined) {
          this.#selection = selection;
          this.#stage?.show(this.#hand.text, selection);
        }
        this.#changed();
        resolve();
      } catch (error) {
        reject(error);
      }
    };
    this.#changing.push(run);
    if (this.#stage === undefined) run();
    else this.#stage.whenComposed(run);
    return promise;
  }

  #changed(): void {
    this.#view = this.#viewNow();
    for (const listener of this.#listeners) listener();
    this.#deps.onChange();
  }

  #viewNow(): ChangedTextView {
    const { state } = this.#kept;
    const notReplaced = this.#replaced === "tooLong" ? ({ is: "notReplaced" } as const) : undefined;
    const notice = this.#kept.notice ?? notReplaced;
    const news = this.#news();
    const search = news !== undefined && "search" in news ? news.search : undefined;
    const found = search?.state === "found" && search.number !== undefined ? this.#selection : undefined;
    return { state, notice, acts: notice === undefined ? [] : actsOf(notice), news, found };
  }

  #news(): ScreenTextEditNews | undefined {
    const { state } = this.#kept;
    if (state === "tooLarge" || state === "readOnly") return { state };
    const { edited } = this.#hand;
    if (edited === undefined || state === "failed") return undefined;
    const { encoding, lineEnd, size } = edited;
    const search = this.#search.news(this.text, this.#selection);
    return {
      state: state === "editing" ? "editing" : "elsewhere",
      ...(edited.isChanged ? { isChanged: true } : {}),
      ...(this.#kept.isSaving ? { isSaving: true } : {}),
      ...(state === "editing" && edited.canUndo ? { canUndo: true } : {}),
      ...(state === "editing" && edited.canRedo ? { canRedo: true } : {}),
      encoding,
      lineEnd,
      ...(edited.hasMixedLineEnds ? { hasMixedLineEnds: true } : {}),
      ...this.#deps.logic.placeOf(this.#selection.to),
      size,
      ...(search === undefined ? {} : { search }),
      ...(state === "editing" && typeof this.#replaced === "number" ? { replaced: this.#replaced } : {}),
    };
  }
}
