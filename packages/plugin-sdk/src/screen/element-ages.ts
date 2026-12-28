import type { ScreenUserMessage } from "@fdash-app/contracts";
import type { Description, PressPlace } from "./description.ts";

/**
 * Since which update the user interface has each element. The user acted on what they saw: something done to an
 * element that is another one by now was not meant for it.
 */
export class ElementAges {
  readonly #known = new Map<string, { readonly identity: string; readonly since: number }>();
  /** What the user pressed last, and the update they had then. */
  #pressed: { readonly what: string; readonly version: number } | undefined;
  /** The first update about the file that a viewer shows now. */
  #ofFile = 0;
  /** The last update in which a button was grave (`gravePresses`). */
  readonly #grave = new Map<string, number>();
  /** The field of the file before whose text was refused last. */
  #refused: string | undefined;

  told(drawing: Description, version: number): void {
    for (const id of drawing.elements.keys()) {
      const identity = drawing.identityOf(id) ?? "";
      if (this.#known.get(id)?.identity !== identity) this.#known.set(id, { identity, since: version });
    }
    for (const press of drawing.gravePresses()) this.#grave.set(pressKey(press), version);
    for (const id of this.#known.keys()) if (!drawing.elements.has(id)) this.#known.delete(id);
  }

  isAnother({ id, seen }: ScreenUserMessage, told: Description | undefined, newest: Description): boolean {
    const now = newest.identityOf(id);
    return now === undefined || told?.identityOf(id) !== now || seen < (this.#known.get(id)?.since ?? 0);
  }

  /** A viewer went to another file, which the update `version` will be the first to show. */
  stepped(version: number): void {
    this.#ofFile = version;
    this.#refused = undefined;
  }

  /**
   * What the user did to something of the file before. What belongs to the user counts, and so does what may only step: whoever steps
   * fast presses before they see the next file. A yes counts for the file it was given for, also where the button asks nothing by now.
   */
  isForFileBefore(message: ScreenUserMessage, drawing: Description): boolean {
    if (message.seen >= this.#ofFile || drawing.isOfUser(message.id)) return false;
    if (message.type === "press")
      return drawing.isGrave(message) || (this.#grave.get(pressKey(message)) ?? -1) >= message.seen;
    // A card is a choice about the file; a row may lead to another one.
    if (message.type === "open") return drawing.elements.get(message.id)?.type === "cards";
    return TO_FILE.has(message.type);
  }

  /** Whether the user has to hear that it did not count. The Enter after a refused text says nothing more. */
  isNews({ type, id }: ScreenUserMessage): boolean {
    if (type === "submit") return this.#refused !== id;
    if (type === "change") this.#refused = id;
    return true;
  }

  pressed(message: ScreenUserMessage, version: number): void {
    this.#pressed = { what: whatOf(message), version };
  }

  /** The second half of a double-click: the first did what it should, so nothing is lost. */
  isRepeated(message: ScreenUserMessage): boolean {
    return this.#pressed?.what === whatOf(message) && message.seen <= this.#pressed.version;
  }
}

/** Of all rows as one: what a button of a row asks is about what is in the file. */
const pressKey = ({ id, action }: PressPlace) => JSON.stringify([id, action]);

/** What is done to something that stands in the screen of a file. */
const TO_FILE: ReadonlySet<ScreenUserMessage["type"]> = new Set([
  "change",
  "submit",
  "edit",
  "paste",
  "select",
]);

/** The keyboard says a key again that the user holds down. */
export const isHeld = (message: ScreenUserMessage): boolean => "held" in message && message.held === true;

/** Which thing the user did, the same for each time they do it. */
export const whatOf = (message: ScreenUserMessage) => {
  const { type, id } = message;
  if (type === "press") return JSON.stringify([type, id, message.row, message.action]);
  if (type === "shortcut") return JSON.stringify([type, id, message.name]);
  return JSON.stringify([type, id, type === "open" ? message.row : undefined]);
};
