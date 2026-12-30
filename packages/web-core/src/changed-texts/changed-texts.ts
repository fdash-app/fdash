/** The texts that are edited in this window. One stays as it is behind other tabs, with its undo, until its tab closes. */
import { formatPathText, type VfsPathDto } from "@fdash-app/contracts";
import type { CoreClient, CoreSignal } from "../ports/core-client.ts";
import type { UnsavedTabs } from "../workspace/unsaved-tabs.ts";
import type { ChangedText } from "./changed-text.ts";
import { LEAVE_LETTERS } from "./leaving.ts";
import type { RescuedText } from "./ports.ts";

/** So many without changes are kept behind others. */
const MOST = 4;
/** What a request has beside the steps. */
const REQUEST_LETTERS = 1_000;

export interface TextToChange {
  readonly tabId: string;
  /** Which of the texts of a screen it is. */
  readonly element: string;
  readonly path: VfsPathDto;
}

const keyOf = ({ tabId, element, path }: TextToChange) =>
  JSON.stringify([tabId, element, formatPathText(path)]);

interface Open {
  readonly tabId: string;
  readonly text: ChangedText;
  drawn: number;
}

export interface ChangedTextsDeps {
  readonly client: Pick<CoreClient, "subscribe" | "reportChangedFilesInUse">;
  readonly unsaved: Pick<UnsavedTabs, "tell">;
  readonly hasTab: (tabId: string) => boolean;
}

export class ChangedTexts {
  readonly #deps: ChangedTextsDeps;
  /** The one used last is the last one. */
  readonly #open = new Map<string, Open>();
  /** The tabs that were told to have unsaved changes. */
  #marked: ReadonlySet<string> = new Set();
  #inUse = "[]";
  readonly #listeners = new Set<() => void>();
  #unsubscribe: (() => void) | undefined;

  constructor(deps: ChangedTextsDeps) {
    this.#deps = deps;
  }

  /**
   * The text of a file at its place; `make` opens it when it is not open yet, or its logic broke: the new one goes on with `rescued`.
   * `onChange` of it has to be `changed` of this.
   */
  of(place: TextToChange, make: (rescued: RescuedText | undefined) => ChangedText): ChangedText {
    const key = keyOf(place);
    const known = this.#open.get(key);
    const isGood = known !== undefined && !known.text.isBroken;
    const open = isGood ? known : { tabId: place.tabId, text: make(known?.text.rescued), drawn: 0 };
    if (known !== open) known?.text.end();
    this.#open.delete(key);
    this.#open.set(key, open);
    this.#unsubscribe ??= this.#deps.client.subscribe((signal) => this.#heard(signal));
    this.#forgetOld();
    return open.text;
  }

  /** The text of a file at its place when it is open. */
  known(of: TextToChange): ChangedText | undefined {
    return this.#open.get(keyOf(of))?.text;
  }

  /** Somebody shows it, until what this answers is called. */
  shown(text: ChangedText): () => void {
    const open = [...this.#open.values()].find((one) => one.text === text);
    if (open === undefined) return () => undefined;
    if (open.drawn === 0) text.lookAgain();
    open.drawn += 1;
    return () => {
      open.drawn -= 1;
    };
  }

  /** Forgets a text, so that the next `of` opens it anew. */
  drop(text: ChangedText): void {
    for (const [key, open] of this.#open) if (open.text === text) this.#end(key, open);
  }

  /** Tells of every change of a text. */
  readonly subscribe = (listener: () => void): (() => void) => {
    this.#listeners.add(listener);
    return () => this.#listeners.delete(listener);
  };

  readonly changed = (): void => {
    const unsaved = new Set([...this.#open.values()].flatMap((it) => (it.text.isUnsaved ? [it.tabId] : [])));
    const before = this.#marked;
    this.#marked = unsaved;
    for (const tabId of unsaved)
      if (!before.has(tabId)) {
        const all = (act: (text: ChangedText) => Promise<boolean>) => async () => {
          const texts = [...this.#open.values()].filter((it) => it.tabId === tabId && it.text.isUnsaved);
          return (await Promise.all(texts.map(({ text }) => act(text)))).every(Boolean);
        };
        this.#deps.unsaved.tell(tabId, {
          // The user says so to fdash itself. A plugin that may not save directly still gets the preview.
          save: all((text) => text.save(true)),
          keep: all((text) => text.keep()),
          discard: all((text) => text.discard()),
          isKept: () => [...this.#open.values()].every((it) => it.tabId !== tabId || it.text.isKept),
        });
      }
    for (const tabId of before)
      if (!unsaved.has(tabId) && this.#deps.hasTab(tabId)) this.#deps.unsaved.tell(tabId, null);
    this.#report();
    this.#endLeft();
    for (const listener of this.#listeners) listener();
  };

  /** The tabs are others now. */
  readonly tabsChanged = (): void => {
    for (const { text, tabId } of this.#open.values())
      if (!this.#deps.hasTab(tabId) && !text.isKept) void text.keep();
    this.#endLeft();
  };

  /** Whether `leave` would leave something behind. */
  get isAtRisk(): boolean {
    const texts = [...this.#open.values()].map(({ text }) => text);
    const letters = texts.map(({ leaveLetters }) => leaveLetters).filter((count) => count > 0);
    const all = letters.reduce((sum, count) => sum + count + REQUEST_LETTERS, -REQUEST_LETTERS);
    return texts.some((text) => text.isAtRisk) || all > LEAVE_LETTERS;
  }

  /** Gives the core all that it has not yet. */
  flush(): void {
    for (const { text } of this.#open.values()) if (text.isUnsent) void text.keep();
  }

  /** The page goes away now. */
  leave(): void {
    let room = LEAVE_LETTERS;
    for (const { text } of this.#open.values()) {
      const letters = text.leave(room);
      if (letters > 0) room -= letters + REQUEST_LETTERS;
    }
  }

  /** The page that went away is there again as it was. */
  comeBack(): void {
    for (const { text } of this.#open.values()) text.connected();
  }

  /** The user came back to the window: another program may have written the files. */
  lookAgain(): void {
    for (const { text, drawn } of this.#open.values()) if (drawn > 0) text.lookAgain();
  }

  closeAll(): void {
    for (const [key, open] of this.#open) this.#end(key, open);
    this.#unsubscribe?.();
    this.#unsubscribe = undefined;
  }

  /**
   * Ends the texts whose tab closed or went to another window, which goes on once everything has reached the core. One with something that
   * did not get there stays until it does: the page asks before it goes with it.
   */
  #endLeft(): void {
    for (const [key, open] of this.#open)
      if (!this.#deps.hasTab(open.tabId) && open.text.isKept) this.#end(key, open);
  }

  #end(key: string, { text }: Open): void {
    this.#open.delete(key);
    text.end();
    this.#report();
  }

  #forgetOld(): void {
    let more = this.#open.size - MOST;
    for (const [key, open] of [...this.#open].slice(0, -1)) {
      if (more <= 0) return;
      const { text, drawn } = open;
      if (drawn > 0 || text.isUnsaved || text.isUnsent) continue;
      this.#end(key, open);
      more -= 1;
    }
  }

  #report(): void {
    const ids = [...this.#open.values()].flatMap(({ text }) => text.id ?? []).sort();
    const inUse = JSON.stringify(ids);
    if (inUse === this.#inUse) return;
    this.#inUse = inUse;
    this.#deps.client.reportChangedFilesInUse(ids);
  }

  #heard(signal: CoreSignal): void {
    const texts = [...this.#open.values()].map(({ text }) => text);
    if (signal.type === "event") {
      const { message } = signal;
      if (message.type === "changedFile.changed") for (const text of texts) text.heard(message.payload);
    } else if (signal.type === "resync") for (const text of texts) text.connected();
  }
}
