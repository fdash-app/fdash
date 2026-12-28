import { describe, type Handled, type Part } from "./part.ts";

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

/** What fdash kept for a state, as long as nobody has changed it. */
interface Kept {
  readonly value: unknown;
  readonly beginning: unknown;
  /** Writes the state without changing what is kept. */
  readonly show: (value: unknown) => void;
  /** An element cannot show it, such as a choice that is not there (yet), so the state is at its beginning meanwhile. */
  isHidden: boolean;
}
const restored = new WeakMap<AnyState, Kept>();

/** The states of `remembered`. */
const ofUser = new WeakSet<AnyState>();

/** The state is how the user likes the screen, and not about a file. */
export const belongsToUser = (state: AnyState) => void ofUser.add(state);

/** A state that begins with a value: `state(true)`, `state<"all" | "late">("all")`. */
export function state<T>(beginning: T): State<T> {
  let value = beginning;
  const made: State<T> = {
    get: () => value,
    set: (next) => {
      value = next;
      restored.delete(made);
    },
  };
  shows.set(made, (next) => {
    value = next as T;
  });
  return made;
}
const shows = new WeakMap<AnyState, Kept["show"]>();

/** Gives a state the value that fdash kept for it. */
export function restore(state: AnyState, value: unknown): void {
  const show = shows.get(state);
  if (show === undefined) {
    // One that the author made themselves.
    state.set(value as never);
    return;
  }
  restored.set(state, { value, beginning: state.get(), show, isHidden: false });
  show(value);
}

/** What fdash has to keep of the state: a value that could not be shown stays until somebody changes the state. */
export function toKeep(state: AnyState): unknown {
  const kept = restored.get(state);
  return kept?.isHidden === true ? kept.value : state.get();
}

/** Whether the state is at its beginning because an element could not show what was kept. */
export const isHidden = (state: AnyState): boolean => restored.get(state)?.isHidden === true;

/** Shows what fdash kept for the state where the element can, and the beginning where it cannot. */
function putRight(state: AnyState, canShow: (value: unknown) => boolean): void {
  const kept = restored.get(state);
  if (kept === undefined || kept.isHidden === !canShow(kept.value)) return;
  kept.isHidden = !kept.isHidden;
  kept.show(kept.isHidden ? kept.beginning : kept.value);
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
      const marked = (part: P): P =>
        ofUser.has(state)
          ? {
              ...part,
              [describe]: (id, to) => {
                part[describe](id, to);
                to.ofUser(id);
              },
            }
          : part;
      const bound = marked(make(state.get(), set));
      const onChange = (handler: (value: Given) => Handled) =>
        marked(
          make(state.get(), (value) => {
            set(value);
            return handler(value);
          }),
        );
      return { ...bound, onChange };
    },
    value: (shown) => ({ onChange: (handler) => make(shown, handler) }),
  };
}
