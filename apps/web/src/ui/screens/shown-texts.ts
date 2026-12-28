import type { OpenText } from "../../features/text-viewer/open-texts.ts";
import type { TextSession } from "../../features/text-viewer/text-session.ts";

/** The texts that a screen draws, by the numbers of their views, for the parts that say something of one. */
export class ShownTexts {
  readonly #texts = new Map<number, OpenText>();
  readonly #filling = new Set<OpenText>();
  readonly #listeners = new Set<() => void>();

  /** The text is drawn from now on, until what this answers is called. `fills`: it takes the height that is left. */
  show(view: number, text: OpenText, fills = false): () => void {
    this.#texts.set(view, text);
    if (fills) this.#filling.add(text);
    this.#tell();
    return () => {
      this.#filling.delete(text);
      if (this.#texts.get(view) !== text) return;
      this.#texts.delete(view);
      this.#tell();
    };
  }

  of(view: number): TextSession | undefined {
    return this.#texts.get(view)?.session;
  }

  /** The one text that the screen is about, if there is one: it takes the keys that a button leaves over. */
  get filling(): OpenText | undefined {
    const [first, second] = this.#filling;
    return second === undefined ? first : undefined;
  }

  readonly subscribe = (listener: () => void): (() => void) => {
    this.#listeners.add(listener);
    return () => this.#listeners.delete(listener);
  };

  #tell(): void {
    for (const listener of this.#listeners) listener();
  }
}
