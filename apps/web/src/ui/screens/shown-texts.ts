import type { ScreenTextViewAct } from "@fdash-app/contracts";
import { type ChangedText, usefulActs } from "@fdash-app/web-core";
import type { OpenText } from "../../features/text-viewer/open-texts.ts";

/** A text that is read, or one that is edited. */
export type ShownText = { readonly read: OpenText } | { readonly edited: ChangedText };

/** The texts that a screen draws, by the numbers of their views, for the parts that say something of one. */
export class ShownTexts {
  readonly #texts = new Map<number, ShownText>();
  readonly #filling = new Set<ShownText>();
  readonly #listeners = new Set<() => void>();

  /** The text is drawn from now on, until what this answers is called. `fills`: it takes the height that is left. */
  show(view: number, text: ShownText, fills = false): () => void {
    this.#texts.set(view, text);
    if (fills) this.#filling.add(text);
    const unsubscribe = "edited" in text ? text.edited.subscribe(this.#tell) : undefined;
    this.#tell();
    return () => {
      unsubscribe?.();
      this.#filling.delete(text);
      if (this.#texts.get(view) !== text) return;
      this.#texts.delete(view);
      this.#tell();
    };
  }

  of(view: number): ShownText | undefined {
    return this.#texts.get(view);
  }

  /** What a button can do now with the texts that are edited, by their views, as JSON: the same as long as that is the same. */
  readonly useful = (): string => {
    const edited = [...this.#texts].flatMap(([view, text]) =>
      "edited" in text ? [[view, usefulActs(text.edited.view().news)]] : [],
    );
    return JSON.stringify(Object.fromEntries(edited));
  };

  /** Does something with a text without its plugin. */
  act(view: number, act: ScreenTextViewAct): void {
    const text = this.#texts.get(view);
    if (text === undefined) return;
    if ("edited" in text) text.edited.act(act);
    else if (act.do !== "save" && act.do !== "undo" && act.do !== "redo" && act.do !== "toUtf8")
      text.read.session.tell({ tell: "act", act });
  }

  /** The one text to read that the screen is about, if there is one: it takes the keys that a button leaves over. */
  get filling(): OpenText | undefined {
    const [first, second] = this.#filling;
    return second === undefined && first !== undefined && "read" in first ? first.read : undefined;
  }

  readonly subscribe = (listener: () => void): (() => void) => {
    this.#listeners.add(listener);
    return () => this.#listeners.delete(listener);
  };

  readonly #tell = () => {
    for (const listener of this.#listeners) listener();
  };
}
