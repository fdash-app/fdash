import { checkJson, type JsonValue } from "@fdash-app/contracts";
import type { AnyState } from "./state.ts";

type Values = Readonly<Record<string, JsonValue>>;

/**
 * States that fdash keeps for the screen, by their names: those of `savedState` or of `remembered`. Knows what they had when the
 * screen was opened, and what changed since they were told last.
 */
export class KeptStates {
  /** What the author calls them. */
  readonly name: string;
  readonly #before: Readonly<Record<string, unknown>>;
  readonly #maxBytes: number;
  #states: Readonly<Record<string, AnyState>> | undefined;
  /** What was told last, as JSON text. */
  #told: ReadonlyMap<string, string> = new Map();

  constructor(name: string, before: unknown, maxBytes: number) {
    this.name = name;
    this.#before = isRecord(before) ? before : {};
    this.#maxBytes = maxBytes;
  }

  /** Gives the states what was kept. One whose value has another kind by now keeps the one it begins with. */
  begin<T extends Readonly<Record<string, AnyState>>>(states: T): T {
    if (this.#states !== undefined)
      throw new Error(`A screen has one ${this.name}: put all its values into it`);
    for (const [name, state] of Object.entries(states)) {
      const before = Object.hasOwn(this.#before, name) ? this.#before[name] : undefined;
      // Its kind was compared with that of the value it begins with.
      if (before !== undefined && before !== null && isAlike(before, state.get())) state.set(before as never);
    }
    this.#states = states;
    this.#told = this.#texts();
    return states;
  }

  /** All values and those that changed since the last time, when some did. Throws when they are no JSON or too large. */
  changed(): { readonly all: Values; readonly changes: Values } | undefined {
    const texts = this.#texts();
    const names = [...texts.keys()].filter((name) => texts.get(name) !== this.#told.get(name));
    if (names.length === 0) return undefined;
    const all = Object.fromEntries([...texts].map(([name, text]) => [name, JSON.parse(text)]));
    const checked = checkJson(all, { maxBytes: this.#maxBytes, name: `The ${this.name} of a screen` });
    if (!checked.ok) throw new Error(checked.problem);
    this.#told = texts;
    const values = checked.value as Values;
    return { all: values, changes: Object.fromEntries(names.map((name) => [name, values[name] ?? null])) };
  }

  #texts(): ReadonlyMap<string, string> {
    const states = Object.entries(this.#states ?? {});
    // JSON has no `undefined`; what is empty begins as the author has it when the screen is opened again.
    return new Map(states.map(([name, state]) => [name, JSON.stringify(state.get()) ?? "null"]));
  }
}

const isRecord = (value: unknown): value is Readonly<Record<string, unknown>> =>
  typeof value === "object" && value !== null && !Array.isArray(value);

/** Whether a stored value can stand where one like `other` is expected. */
export function isAlike(value: unknown, other: unknown): boolean {
  if (other === undefined || other === null) return true;
  if (Array.isArray(other)) return Array.isArray(value);
  return typeof other === "object" ? isRecord(value) : typeof value === typeof other;
}
