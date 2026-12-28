import type { TextSession } from "../../features/text-viewer/text-session.ts";

/** The texts that a screen draws, by the numbers of their views, for the parts that say something of one. */
export class ShownTexts {
  readonly #sessions = new Map<number, TextSession>();
  readonly #listeners = new Set<() => void>();

  /** The text is drawn from now on, until what this answers is called. */
  show(view: number, session: TextSession): () => void {
    this.#sessions.set(view, session);
    this.#tell();
    return () => {
      if (this.#sessions.get(view) !== session) return;
      this.#sessions.delete(view);
      this.#tell();
    };
  }

  of(view: number): TextSession | undefined {
    return this.#sessions.get(view);
  }

  readonly subscribe = (listener: () => void): (() => void) => {
    this.#listeners.add(listener);
    return () => this.#listeners.delete(listener);
  };

  #tell(): void {
    for (const listener of this.#listeners) listener();
  }
}
