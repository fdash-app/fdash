import {
  ariaKeys,
  OPEN_MENUS,
  ownShortcutKeys,
  pressedShortcuts,
  type ShortcutKeys,
  TYPING_FIELDS,
} from "@fdash-app/contracts";
import type { FrameKeyEvent } from "./frame-window.ts";
import type { FramePage, ShortcutLabel } from "./page-api.ts";

/** The shortcuts of a page: what fdash says of their keys, and what the page does for them. */
export class PageShortcuts {
  #keys: ShortcutKeys = {};
  readonly #handlers = new Map<string, () => unknown>();

  /** The keys as they are now. */
  take(keys: ShortcutKeys = {}): void {
    this.#keys = keys;
  }

  on(name: string, handler: () => unknown): void {
    this.#keysOf(name);
    this.#handlers.set(name, handler);
  }

  label(name: string): ShortcutLabel {
    const keys = this.#keysOf(name);
    return { text: keys[0] ?? "", aria: ariaKeys(keys) ?? "" };
  }

  /** Whether the press was for a shortcut and the page did something for it. */
  press(event: FrameKeyEvent): boolean {
    if (event.isComposing === true || isIn(event.target, OPEN_MENUS)) return false;
    const names = Object.keys(this.#keys);
    const nameOf = (chord: string) => names.find((name) => this.#keys[name]?.includes(chord));
    const handler = pressedShortcuts(event, isIn(event.target, TYPING_FIELDS), nameOf)
      .map((name) => this.#handlers.get(name))
      .find((each) => each !== undefined);
    return handler !== undefined && handler() !== false;
  }

  #keysOf(name: string): readonly string[] {
    const keys = ownShortcutKeys(name) ?? this.#keys[name];
    if (keys === undefined) throw new Error(`The manifest names no shortcut "${name}" for this page`);
    return keys;
  }
}

/** Whether what has the focus is, or is in, an element that the selector names. */
function isIn(target: unknown, selector: string): boolean {
  const { closest } = (target ?? {}) as { closest?: (selector: string) => unknown };
  return typeof closest === "function" && (closest.call(target, selector) ?? null) !== null;
}

/** A button that a shortcut presses, too (a DOM element is one). */
export interface ShortcutButton {
  title: string;
  setAttribute(name: "aria-keyshortcuts", value: string): void;
  removeAttribute(name: "aria-keyshortcuts"): void;
}

/**
 * Shows the keys of a shortcut at its button, also after the user changed them: behind its `title` ("Find (Ctrl+F)"), which the page
 * gives without them, and for screen readers.
 */
export function showShortcut(
  page: Pick<FramePage, "shortcut" | "onContext">,
  button: ShortcutButton,
  name: string,
): void {
  const { title } = button;
  const show = () => {
    const { text, aria } = page.shortcut(name);
    button.title = text === "" ? title : `${title} (${text})`;
    if (aria === "") button.removeAttribute("aria-keyshortcuts");
    else button.setAttribute("aria-keyshortcuts", aria);
  };
  show();
  page.onContext(show);
}
