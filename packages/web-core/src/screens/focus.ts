import { SCREEN_ROOT, type ScreenElement } from "@fdash-app/contracts";
import { arranged } from "./arrangement.ts";
import { childrenOf, type ScreenDescription } from "./description.ts";
import type { ScreenView } from "./screen-view.ts";

const TAKE_FOCUS: ReadonlySet<string> = new Set(["textField", "checkbox", "select"]);

interface FieldToFocus {
  readonly id: string;
  /** The sections around it, which may be folded. */
  readonly sections: readonly string[];
}

/** The field that a plugin wants the focus in. It is given once, by who draws that field; what the user does before that ends it. */
export class AskedFocus {
  #field: string | undefined;
  /** The user went into a text field, or typed in it, after everything else they did. */
  #isInText = false;
  /** The last message to the plugin before they typed. */
  #typedAfter: number | undefined;
  /** What the plugin wants now is its first answer to what was typed last. */
  #isAnswered = false;

  /**
   * Finds the field with a `key` that can be used: in the open dialog, else the first one of the screen. Answers the folded sections
   * with those around it opened, or `undefined` when there is none. Who is typing keeps the focus, unless it is that what the plugin
   * answers.
   */
  ask(
    { screen, folded }: Pick<ScreenView, "screen" | "folded">,
    key: string,
  ): ScreenView["folded"] | undefined {
    const found = fieldIn(
      screen,
      [arranged(screen).dialog ?? SCREEN_ROOT],
      (element) => keyOf(element) === key,
      [],
    );
    if (found !== undefined && this.#isInText && !this.#isAnswered) return folded;
    this.#field = found?.id ?? this.#field;
    return found && opened(folded, found.sections);
  }

  /** The user goes into this field by its shortcut, so a plugin does not take them away. Answers the sections as `ask` does. */
  goTo({ screen, folded }: Pick<ScreenView, "screen" | "folded">, field: string): ScreenView["folded"] {
    this.entered();
    this.#field = field;
    const found = fieldIn(screen, [SCREEN_ROOT], ({ id }) => id === field, []);
    return opened(folded, found?.sections ?? []);
  }

  /** The field that still gets it. */
  get field(): string | undefined {
    return this.#field;
  }

  /** Whether a field gets it now. */
  take(id: string): boolean {
    const isAsked = this.#field === id;
    if (isAsked) this.forget();
    return isAsked;
  }

  /** The wish is over: a field got it, the user did something, or a drawing had no such field. */
  forget(): void {
    this.#field = undefined;
  }

  /** The user went into a text field by themselves, or types in one that says so only at its end. */
  entered(): void {
    this.#isInText = true;
    this.#typedAfter = undefined;
    this.#isAnswered = false;
  }

  /** The user changed a field or a cell. `after`: the last message to the plugin before that. */
  changed(what: ScreenElement | "cell", after: number): void {
    this.forget();
    this.#isInText = what === "cell" || what.type === "textField";
    this.#typedAfter = this.#isInText ? after : undefined;
    this.#isAnswered = false;
  }

  /** The user did something else. */
  acted(): void {
    this.forget();
    this.#isInText = false;
    this.#typedAfter = undefined;
  }

  /** The plugin has answered the messages up to `now`, before that those up to `before`. */
  answered(before: number, now: number): void {
    const after = this.#typedAfter;
    this.#isAnswered = after !== undefined && before <= after && after < now;
  }
}

const opened = (folded: ScreenView["folded"], sections: readonly string[]): ScreenView["folded"] =>
  new Map([...folded, ...sections.map((id) => [id, false] as const)]);

const keyOf = (element: ScreenElement) => ("keyed" in element ? element.key : undefined);

function fieldIn(
  screen: ScreenDescription,
  ids: readonly string[],
  isIt: (element: ScreenElement) => boolean,
  sections: readonly string[],
): FieldToFocus | undefined {
  for (const id of ids) {
    const element = screen.elements.get(id);
    if (element === undefined) continue;
    const isOff = "disabled" in element && element.disabled === true;
    if (TAKE_FOCUS.has(element.type) && isIt(element) && !isOff) return { id, sections };
    const around = element.type === "section" ? [...sections, id] : sections;
    const inside = fieldIn(screen, childrenOf(element), isIt, around);
    if (inside !== undefined) return inside;
  }
  return undefined;
}
