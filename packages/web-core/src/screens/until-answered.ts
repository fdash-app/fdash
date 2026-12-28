import type { ScreenMessage } from "@fdash-app/contracts";
import type { ScreenDescription } from "./description.ts";
import type { Unnumbered } from "./outbox.ts";
import { Pastes } from "./pastes.ts";
import type { ShownFile } from "./shown-file.ts";
import type { Unstored } from "./unstored.ts";
import type { UserAction } from "./user-action.ts";

interface Told {
  readonly id: string;
  readonly place: number;
  /** Of the message, once it was said. */
  n: number;
  /**
   * The drawing in which the user began to move it, until it is answered, as of a typed text: a key moves it on from there, and in a
   * viewer the same border may be about another file by now.
   */
  readonly seen: number;
  /** The user may move it on, so nothing is said yet. */
  isHeld: boolean;
}

/** What the user did that stays as it is until the plugin has answered it: pasted cells, and borders whose place the plugin keeps. */
export class UntilAnswered {
  readonly #shownFile: ShownFile;
  readonly #pastes = new Pastes();
  #told: readonly Told[] = [];
  /** Borders that came from the session before. */
  readonly #returned = new Set<string>();
  /** Where the user put the borders, in percent, by their ids. Another object once one changes. */
  places: ReadonlyMap<string, number> = new Map();

  constructor(shownFile: ShownFile) {
    this.#shownFile = shownFile;
  }

  /**
   * Those for the session after this one; not what came from one before, as perhaps it is what ends them, nor what was moved in the file
   * before.
   */
  get ownPlaces(): ReadonlyMap<string, number> {
    const own = this.#told.filter(
      ({ id, seen }) => !this.#returned.has(id) && !this.#shownFile.isAfter(seen),
    );
    return new Map(own.map(({ id, place }) => [id, place]));
  }

  /** A border goes back where the user put it in the session before. */
  putBack(id: string, place: number, seen: number, say: (message: Unnumbered) => number): void {
    const action = { type: "change", id, value: place } as const;
    this.add(action, seen)?.(say({ ...action, seen }));
    this.#returned.add(id);
  }

  /** Answers what takes the number of its message. `seen`: the drawing it was done in. */
  add(action: UserAction, seen: number): ((n: number) => void) | undefined {
    if (action.type === "paste") return numbering(this.#pastes.add(action.id, action.lines));
    if (action.type !== "change") return undefined;
    this.#returned.delete(action.id);
    return numbering(this.#put({ id: action.id, place: action.value, seen, isHeld: false }));
  }

  /** A border was moved by a key, and more presses may follow: it stands there, and the plugin hears of it with `sayHeld`. */
  hold(id: string, place: number, seen: number): void {
    this.#returned.delete(id);
    const begun = this.#told.find((one) => one.id === id)?.seen ?? seen;
    this.#put({ id, place, seen: begun, isHeld: true });
  }

  get isHolding(): boolean {
    return this.#told.some(({ isHeld }) => isHeld);
  }

  sayHeld(say: (message: Unnumbered) => number): void {
    const held = this.#told.filter(({ isHeld }) => isHeld);
    // All at first: whoever says something may ask for what is held before it.
    for (const one of held) one.isHeld = false;
    for (const one of held) one.n = say({ type: "change", id: one.id, seen: one.seen, value: one.place });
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

  #put(one: Omit<Told, "n">): Told {
    const told = { ...one, n: Number.POSITIVE_INFINITY };
    this.#keep([...this.#told.filter(({ id }) => id !== told.id), told]);
    return told;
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
