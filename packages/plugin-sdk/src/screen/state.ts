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
  own.set(made, {
    beginning,
    show: (next) => {
      value = next as T;
    },
  });
  return made;
}
/** What an author who made a state themselves does not have. */
const own = new WeakMap<AnyState, Pick<Kept, "beginning" | "show">>();

/** The value the author gave the state, whatever it has now. */
const beginningOf = (state: AnyState): unknown => own.get(state)?.beginning;

/** Gives a state the value that fdash kept for it. */
export function restore(state: AnyState, value: unknown): void {
  const made = own.get(state);
  if (made === undefined) {
    // One that the author made themselves.
    state.set(value as never);
    return;
  }
  restored.set(state, { ...made, value, isHidden: false });
  made.show(value);
}

/** What fdash has to keep of the state: a value that could not be shown stays until somebody changes the state. */
export function toKeep(state: AnyState): unknown {
  const kept = restored.get(state);
  return kept?.isHidden === true ? kept.value : state.get();
}

/** Whether the state is at its beginning because an element could not show what was kept. */
export const isHidden = (state: AnyState): boolean => restored.get(state)?.isHidden === true;

/** Shows what fdash kept for the state where the element can, and the beginning where it cannot. */
export function putRight(state: AnyState, canShow: (value: unknown) => boolean): void {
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
 * `onChange(...)`. `Shown`: what it can show, `Given`: what the user can make of it, `Held`: what a state may hold that it is bound to.
 */
export interface NeedsValue<P extends Part, Given, Shown = Given, Held = Shown> {
  /**
   * The usual way: the element shows what the state has, and the user changes it. `onChange` after it is for what happens besides, and
   * runs once the state has the new value.
   */
  readonly bind: (state: {
    readonly get: () => Held;
    readonly set: (value: Given) => void;
  }) => P & Valued<P, Given>;
  /** For a value that the plugin decides about: one that is computed, asked about first, or put right before it counts. */
  readonly value: (shown: Shown) => Valued<P, Given>;
}

/**
 * Makes an element that takes its value by `bind` or by `value`. `make` knows only the second. `canShow`: whether a value that an
 * older version of the plugin left can stand in it. `beginning`: what the author gave the state, when it is bound to one that they
 * did not make themselves.
 */
export function needsValue<P extends Part, Given extends Shown, Shown extends Held = Given, Held = Shown>(
  make: (shown: Held, onChange: (value: Given) => Handled, beginning?: unknown) => P,
  canShow: (value: unknown) => boolean,
): NeedsValue<P, Given, Shown, Held> {
  return {
    bind: (state) => {
      putRight(state, canShow);
      const { set } = state;
      const beginning = beginningOf(state);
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
      const bound = marked(make(state.get(), set, beginning));
      const onChange = (handler: (value: Given) => Handled) =>
        marked(
          make(
            state.get(),
            (value) => {
              set(value);
              return handler(value);
            },
            beginning,
          ),
        );
      return { ...bound, onChange };
    },
    value: (shown) => ({ onChange: (handler) => make(shown, handler) }),
  };
}
