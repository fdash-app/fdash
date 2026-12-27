import { type CarriedScreen, SCREEN_ROOT, type ScreenElementOf } from "@fdash-app/contracts";
import { elementOf, type ScreenDescription } from "./description.ts";

type Kind = "dialogs" | "records";
/** The parts of one kind, each with the number of the message that said it is closed. */
type Closed = ReadonlyMap<string, number>;

export interface ClosedPart {
  readonly kind: Kind;
  readonly id: string;
}

/** What a `dismiss` of this element closes. */
export function closedBy(screen: ScreenDescription, id: string): ClosedPart | undefined {
  if (elementOf(screen, id, "dialog") !== undefined) return { kind: "dialogs", id };
  const record = elementOf(screen, id, "split")?.details?.record;
  return record === undefined ? undefined : { kind: "records", id: record };
}

/**
 * What lies over the screen and the user closed: dialogs by their id, details that cover the list by their record (a plugin
 * chooses both names, so they are kept apart). fdash closes them itself, so what the user does next reaches what they see then,
 * whenever the plugin answers; and a plugin that does not take them away must not keep the user in them.
 */
export class ClosedParts {
  #closed: Readonly<Record<Kind, Closed>>;

  constructor(carried?: CarriedScreen["closed"]) {
    const taken = (kind: Kind) => new Map(carried?.[kind].map(({ id, n }) => [id, n]));
    this.#closed = { dialogs: taken("dialogs"), records: taken("records") };
  }

  /** For the window that goes on with the session. */
  carried(): CarriedScreen["closed"] {
    const listed = (kind: Kind) => [...this.#closed[kind]].map(([id, n]) => ({ id, n }));
    return { dialogs: listed("dialogs"), records: listed("records") };
  }

  has({ kind, id }: ClosedPart): boolean {
    return this.#closed[kind].has(id);
  }

  close({ kind, id }: ClosedPart, n: number): void {
    this.#closed = { ...this.#closed, [kind]: new Map(this.#closed[kind]).set(id, n) };
  }

  /** The screen without what the user closed. */
  hiddenIn(screen: ScreenDescription): ScreenDescription {
    const { dialogs, records } = this.#closed;
    if (this.#isEmpty) return screen;
    const elements = new Map(screen.elements);
    for (const element of screen.elements.values())
      if (element.type === "split") elements.set(element.id, uncovered(element, records));
    const root = elementOf(screen, SCREEN_ROOT, "screen");
    if (root !== undefined)
      elements.set(SCREEN_ROOT, { ...root, children: root.children.filter((id) => !dialogs.has(id)) });
    return { ...screen, elements };
  }

  /**
   * Keeps those that stay closed after an update. One that went is forgotten, so it shows when it comes back; and so is one that is
   * still described after the plugin answered something the user pressed later (`pressed`), as that may have opened it again. While
   * the plugin still works on closing a dialog (`busy`) it is on its way out.
   */
  answered(screen: ScreenDescription, pressed: number, answers: number): void {
    if (this.#isEmpty) return;
    const covering = new Set(
      [...screen.elements.values()].flatMap((one) =>
        one.type === "split" && one.details?.open === true ? [one.details.record] : [],
      ),
    );
    const isAskedAgain = (n: number) => pressed > n && answers >= pressed;
    const { dialogs, records } = this.#closed;
    this.#closed = {
      dialogs: new Map(
        [...dialogs].filter(([id, n]) => {
          const dialog = elementOf(screen, id, "dialog");
          return dialog !== undefined && (dialog.busy === true || !isAskedAgain(n));
        }),
      ),
      records: new Map([...records].filter(([record, n]) => covering.has(record) && !isAskedAgain(n))),
    };
  }

  get #isEmpty(): boolean {
    return this.#closed.dialogs.size + this.#closed.records.size === 0;
  }
}

/** The details stay described: they stand beside the list as soon as there is room. */
function uncovered(split: ScreenElementOf<"split">, records: Closed): ScreenElementOf<"split"> {
  if (split.details?.open !== true || !records.has(split.details.record)) return split;
  const { open: _, ...details } = split.details;
  return { ...split, details };
}
