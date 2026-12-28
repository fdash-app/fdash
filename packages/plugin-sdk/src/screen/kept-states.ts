import { checkJson, type JsonValue } from "@fdash-app/contracts";
import { type AnyState, isHidden, restore, toKeep } from "./state.ts";

type Values = Readonly<Record<string, JsonValue>>;
type Texts = ReadonlyMap<string, string>;

/** What fdash has to be told. */
export interface Changed {
  readonly all: Values;
  readonly changes: Values;
}

/**
 * States that fdash keeps for the screen, by their names: those of `savedState` or of `remembered`. Knows what they had when the
 * screen was opened, and what changed since they were told last.
 */
export class KeptStates {
  /** What the author calls them. */
  readonly name: string;
  #before: Readonly<Record<string, unknown>>;
  readonly #maxBytes: number;
  #states: Readonly<Record<string, AnyState>> | undefined;
  /** What they begin with, as JSON text: the author may change a list or an object within the first one. */
  #beginnings: ReadonlyMap<string, string | undefined> = new Map();
  /** Those at their beginning, as an element cannot show what was kept. */
  #hidden: readonly AnyState[] = [];
  /** What fdash has, as JSON text. */
  #told: Texts = new Map();
  /** All of them as they were when fdash did not take them: it is asked again once they are others. */
  #refused: Texts | undefined;
  /** Why they cannot be sent as they are now. */
  #unfit: string | undefined;
  /** Why fdash did not take them. It stands until fdash took them, or it would blink with each change. */
  #refusal: string | undefined;

  constructor(name: string, before: unknown, maxBytes: number) {
    this.name = name;
    this.#before = isRecord(before) ? before : {};
    this.#maxBytes = maxBytes;
  }

  /** Why fdash does not have them as they are now. */
  get problem(): string | undefined {
    return this.#unfit ?? this.#refusal;
  }

  /** Gives the states what was kept. One whose value has another kind by now keeps the one it begins with. */
  begin<T extends Readonly<Record<string, AnyState>>>(states: T): T {
    if (this.#states !== undefined)
      throw new Error(`A screen has one ${this.name}: put all its values into it`);
    const beginnings = new Map<string, string | undefined>();
    for (const [name, state] of Object.entries(states)) {
      const beginning = state.get();
      const problem = notJson(beginning);
      if (problem !== undefined) throw new Error(this.#cannotKeep(name, problem));
      beginnings.set(name, JSON.stringify(beginning));
      if (!Object.hasOwn(this.#before, name)) continue;
      const kept = this.#before[name];
      // JSON has one empty value, and an emptied field is `undefined`.
      if (kept === null) restore(state, beginning === null ? null : undefined);
      else if (isAlike(kept, beginning)) restore(state, kept);
    }
    this.#states = states;
    this.#beginnings = beginnings;
    this.#told = this.#texts();
    return states;
  }

  /** The states are as they began: what was kept belonged to something else, and fdash has dropped it. */
  restart(): void {
    this.#before = {};
    for (const [name, state] of Object.entries(this.#states ?? {})) {
      const text = this.#beginnings.get(name);
      state.set((text === undefined ? undefined : JSON.parse(text)) as never);
    }
    this.#told = this.#texts();
    this.#refused = undefined;
    this.#unfit = undefined;
    this.#refusal = undefined;
  }

  /** Whether other states than the last time are at their beginning, as an element cannot show what was kept. */
  haveMoved(): boolean {
    const before = this.#hidden;
    this.#hidden = Object.values(this.#states ?? {}).filter(isHidden);
    return before.length !== this.#hidden.length || before.some((state) => !this.#hidden.includes(state));
  }

  /** What fdash has to be told now; `undefined` when it has all, or does not take it (`problem`). */
  changed(): Changed | undefined {
    const bad = Object.entries(this.#states ?? {}).flatMap(([name, state]) => {
      const problem = notJson(toKeep(state));
      return problem === undefined ? [] : [this.#cannotKeep(name, problem)];
    });
    this.#unfit = bad[0];
    if (this.#unfit !== undefined) return undefined;
    const texts = this.#texts();
    if (this.#refused !== undefined && isSame(texts, this.#refused)) return undefined;
    // Others now, so what was refused may go again once it is back.
    this.#refused = undefined;
    const names = [...texts.keys()].filter((name) => texts.get(name) !== this.#told.get(name));
    if (names.length === 0) return undefined;
    const all = Object.fromEntries([...texts].map(([name, text]) => [name, JSON.parse(text)]));
    const checked = checkJson(all, { maxBytes: this.#maxBytes, name: `The ${this.name} of a screen` });
    if (!checked.ok) {
      this.#unfit = checked.problem;
      return undefined;
    }
    this.#told = texts;
    const values = checked.value as Values;
    return { all: values, changes: Object.fromEntries(names.map((name) => [name, values[name] ?? null])) };
  }

  /** fdash took what `changed` answered. Answers whether `problem` is another one now. */
  accept(): boolean {
    const hadRefusal = this.#refusal !== undefined;
    this.#refusal = undefined;
    return hadRefusal;
  }

  /** fdash did not take what `changed` answered. */
  refuse({ all, changes }: Changed, problem: string): void {
    const told = new Map(this.#told);
    for (const [name, value] of Object.entries(changes))
      if (told.get(name) === JSON.stringify(value)) told.delete(name);
    this.#told = told;
    this.#refused = new Map(Object.entries(all).map(([name, value]) => [name, JSON.stringify(value)]));
    this.#refusal = problem;
  }

  #texts(): Texts {
    const states = Object.entries(this.#states ?? {});
    return new Map(states.map(([name, state]) => [name, JSON.stringify(toKeep(state)) ?? "null"]));
  }

  #cannotKeep(name: string, what: string): string {
    return `${this.name}.${name} has ${what}, which fdash cannot keep: use texts, numbers, booleans, arrays and plain objects`;
  }
}

const isSame = (some: Texts, others: Texts): boolean =>
  some.size === others.size && [...some].every(([name, text]) => others.get(name) === text);

const isRecord = (value: unknown): value is Readonly<Record<string, unknown>> =>
  typeof value === "object" && value !== null && !Array.isArray(value);

/** Whether a stored value can stand where one like `other` is expected. */
export function isAlike(value: unknown, other: unknown): boolean {
  if (other === undefined || other === null) return true;
  if (Array.isArray(other)) return Array.isArray(value);
  return typeof other === "object" ? isRecord(value) : typeof value === typeof other;
}

/** What in the value JSON would lose without a word, such as "a Set"; `undefined` for a value that comes back as it is. */
function notJson(value: unknown, around: readonly object[] = []): string | undefined {
  if (value === undefined || value === null || typeof value === "string" || typeof value === "boolean")
    return undefined;
  if (typeof value === "number") return Number.isFinite(value) ? undefined : String(value);
  if (typeof value !== "object") return `a ${typeof value}`;
  if (around.includes(value)) return "a value that contains itself";
  const prototype: unknown = Object.getPrototypeOf(value);
  const isPlain = prototype === null || Object.getPrototypeOf(prototype) === null;
  if (!Array.isArray(value) && !isPlain) return `a ${value.constructor.name}`;
  for (const inside of Object.values(value)) {
    const problem = notJson(inside, [...around, value]);
    if (problem !== undefined) return problem;
  }
  return undefined;
}
