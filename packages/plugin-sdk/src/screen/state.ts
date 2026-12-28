import type { Handled, Part } from "./part.ts";

/**
 * A value that the user changes on the screen. An element is bound to it with `bind`; the plugin reads it with `get` and changes it
 * with `set`. What no element changes by itself is a plain variable.
 */
export interface State<T> {
  readonly get: () => T;
  readonly set: (value: T) => void;
}

/** Any state, whatever it holds. */
export interface AnyState {
  readonly get: () => unknown;
  readonly set: (value: never) => void;
}

/** A state that begins with a value: `state(true)`, `state<"all" | "late">("all")`. */
export function state<T>(beginning: T): State<T> {
  let value = beginning;
  return {
    get: () => value,
    set: (next) => {
      value = next;
    },
  };
}

/** What a state had before fdash gave it what it kept, and what that was. */
interface Restored {
  readonly beginning: unknown;
  readonly kept: unknown;
}
const restored = new WeakMap<AnyState, Restored>();

/** Gives a state the value that fdash kept for it. */
export function restore(state: AnyState, kept: unknown): void {
  restored.set(state, { beginning: state.get(), kept });
  state.set(kept as never);
}

/** Whether the state may still have what fdash kept; not once an element could not show that. */
export const isRestored = (state: AnyState): boolean => restored.has(state);

/** An element cannot show what fdash kept for the state, such as a choice that is gone: it begins as the author has it. */
function putRight(state: AnyState, canShow: (value: unknown) => boolean): void {
  const from = restored.get(state);
  if (from === undefined || state.get() !== from.kept || canShow(from.kept)) return;
  restored.delete(state);
  state.set(from.beginning as never);
}

/** An element whose value the plugin gave: it needs to hear what the user makes of it. */
export interface Valued<P extends Part, Given> {
  /** Runs with the new value. What it does not take over does not count; what it throws stands at the element. */
  readonly onChange: (handler: (value: Given) => Handled) => P;
}

/**
 * An element that has a value, before it has one. It is a part of the screen after `bind(state)`, or after `value(...)` with
 * `onChange(...)`. `Shown`: what it can show, `Given`: what the user can make of it.
 */
export interface NeedsValue<P extends Part, Given, Shown = Given> {
  /**
   * The usual way: the element shows what the state has, and the user changes it. `onChange` after it is for what happens besides, and
   * runs once the state has the new value.
   */
  readonly bind: (state: State<Given> | State<Shown>) => P & Valued<P, Given>;
  /** For a value that the plugin decides about: one that is computed, asked about first, or put right before it counts. */
  readonly value: (shown: Shown) => Valued<P, Given>;
}

/**
 * Makes an element that takes its value by `bind` or by `value`. `make` knows only the second. `canShow`: whether a value that an
 * older version of the plugin left can stand in it.
 */
export function needsValue<P extends Part, Given extends Shown, Shown = Given>(
  make: (shown: Shown, onChange: (value: Given) => Handled) => P,
  canShow: (value: unknown) => boolean,
): NeedsValue<P, Given, Shown> {
  return {
    bind: (state) => {
      putRight(state, canShow);
      // Both kinds of state take what the user can give.
      const set: (value: Given) => void = state.set;
      const bound = make(state.get(), set);
      const onChange = (handler: (value: Given) => Handled) =>
        make(state.get(), (value) => {
          set(value);
          return handler(value);
        });
      return { ...bound, onChange };
    },
    value: (shown) => ({ onChange: (handler) => make(shown, handler) }),
  };
}
