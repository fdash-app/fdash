import type { ScreenMessage } from "@fdash-app/contracts";
import type { ScreenDescription } from "./description.ts";
import { Pastes } from "./pastes.ts";
import type { Unstored } from "./unstored.ts";
import type { UserAction } from "./user-action.ts";

interface Told {
  readonly id: string;
  readonly place: number;
  /** Of the message, once it was said. */
  n: number;
}

/** What the user did that stays as it is until the plugin has answered it: pasted cells, and borders whose place the plugin keeps. */
export class UntilAnswered {
  readonly #pastes = new Pastes();
  #told: readonly Told[] = [];
  /** Where the user put the borders, in percent, by their ids. Another object once one changes. */
  places: ReadonlyMap<string, number> = new Map();

  /** Answers what takes the number of its message. */
  add(action: UserAction): ((n: number) => void) | undefined {
    if (action.type === "paste") return numbering(this.#pastes.add(action.id, action.lines));
    if (action.type !== "change") return undefined;
    const told = { id: action.id, place: action.value, n: Number.POSITIVE_INFINITY };
    this.#keep([...this.#told.filter(({ id }) => id !== told.id), told]);
    return numbering(told);
  }

  answered(answers: number, { elements }: ScreenDescription): void {
    this.#pastes.answered(answers);
    this.#keep(this.#told.filter(({ id, n }) => n > answers && elements.has(id)));
  }

  /** A message did not reach the plugin: its border goes back. */
  refused({ type, ...message }: ScreenMessage): void {
    if (type === "change" && "id" in message) this.#keep(this.#told.filter(({ id }) => id !== message.id));
  }

  unstored(screen: ScreenDescription): readonly Unstored[] {
    return this.#pastes.unstored(screen);
  }

  #keep(told: readonly Told[]): void {
    const isSame = told.length === this.#told.length && told.every((one, at) => one === this.#told[at]);
    this.#told = told;
    if (!isSame) this.places = new Map(told.map(({ id, place }) => [id, place]));
  }
}

const numbering = (one: { n: number }) => (n: number) => {
  one.n = n;
};
