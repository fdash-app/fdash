/** The texts of pages that were read, up to a size: beyond it those asked for longest ago are read again when needed. */
export class TextCache {
  readonly #most: number;
  /** The page asked for longest ago first. */
  readonly #texts = new Map<number, string>();
  #length = 0;

  /** `most` characters are kept. */
  constructor(most: number) {
    this.#most = most;
  }

  get(page: number): string | undefined {
    const text = this.#texts.get(page);
    if (text === undefined) return undefined;
    this.#texts.delete(page);
    this.#texts.set(page, text);
    return text;
  }

  set(page: number, text: string): void {
    this.#drop(page);
    this.#texts.set(page, text);
    this.#length += text.length;
    for (const oldest of this.#texts.keys()) {
      if (this.#length <= this.#most) return;
      this.#drop(oldest);
    }
  }

  #drop(page: number): void {
    this.#length -= this.#texts.get(page)?.length ?? 0;
    this.#texts.delete(page);
  }
}
