/** A save that the user wants, from the press of the button until the file has the text. */

interface Wanted {
  readonly directly: boolean;
  /** The last step that was there when they wanted it. */
  readonly upTo: number;
  readonly heard: readonly ((isSaved: boolean) => void)[];
}

/** The job or the plan of a save in the core. */
export interface RunningSave {
  readonly id: string;
  readonly upTo: number;
  /** Something runs. A plan waits for the user and may be gone without a word, so a save that they want then asks the core again. */
  readonly isJob: boolean;
}

export class SaveWanted {
  #wanted: Wanted | undefined;
  running: RunningSave | undefined;
  /** The last plan that was to be shown, which a newer one replaces. */
  plan: string | undefined;

  /** Answers whether the text up to this step got into the file. A save that waits already takes it with it. */
  want(directly: boolean, upTo: number): Promise<boolean> {
    if (this.running?.isJob === false) this.running = undefined;
    return new Promise((resolve) => {
      this.#wanted = { directly, upTo, heard: [...(this.#wanted?.heard ?? []), resolve] };
    });
  }

  /** What is to be asked of the core now. */
  get next(): Pick<Wanted, "directly" | "upTo"> | undefined {
    return this.running === undefined ? this.#wanted : undefined;
  }

  get isBusy(): boolean {
    return this.#wanted !== undefined || this.running !== undefined;
  }

  /** The steps have other numbers now. */
  renumber(last: number): void {
    if (this.#wanted !== undefined) this.#wanted = { ...this.#wanted, upTo: last };
  }

  /** The file has the text up to this step. */
  saved(upTo: number): void {
    if (this.running !== undefined && this.running.upTo <= upTo) this.running = undefined;
    if (this.#wanted !== undefined && this.#wanted.upTo <= upTo) this.#over(true);
  }

  /** Nothing comes of it. Unless the user wanted that, a notice has to say why: `CoreNews.notSaved`. */
  failed(): void {
    this.running = undefined;
    this.#over(false);
  }

  /** It takes longer: nobody waits for it any more, though it still comes. */
  delayed(): void {
    const heard = this.#wanted?.heard ?? [];
    if (this.#wanted !== undefined) this.#wanted = { ...this.#wanted, heard: [] };
    for (const hear of heard) hear(false);
  }

  #over(isSaved: boolean): void {
    const heard = this.#wanted?.heard ?? [];
    this.#wanted = undefined;
    for (const hear of heard) hear(isSaved);
  }
}
