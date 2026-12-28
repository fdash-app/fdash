import type { CarriedScreen, CarriedText, CarriedTexts } from "@fdash-app/contracts";
import type { ScreenView } from "./screen-view.ts";
import type { Unstored } from "./unstored.ts";

/** What a session leaves to the one that shows the tab after it: what was typed and not stored, and what fdash told. */
export interface Left {
  readonly view: Pick<ScreenView, "notices">;
  /** Where the user put borders whose place the plugin keeps, as far as it did not answer. Each goes on into one session only. */
  borders?(): ReadonlyMap<string, number>;
  unstored(): readonly Unstored[];
}

/** What a screen leaves for the next version of its plugin. */
export interface Ended {
  readonly left: Left | undefined;
  /** Ends when what it had to remember is stored, or could not be. */
  readonly stored: Promise<void>;
}

/** Something typed cannot be sent yet. Before the first drawing (no `opening`) the session before still has what was typed. */
export function isTypedAhead(
  opening:
    | {
        readonly session: Pick<Left, "unstored"> & { readonly isAhead: boolean };
        readonly outbox: { readonly isStuck: boolean };
      }
    | undefined,
  left: Left | undefined,
): boolean {
  if (opening?.session.isAhead === true) return true;
  const waiting = opening === undefined ? left : opening.outbox.isStuck ? opening.session : undefined;
  return waiting !== undefined && waiting.unstored().length > 0;
}

/** What the other window shows as it was here. */
export function carriedView(session: {
  readonly view: Pick<ScreenView, "folded" | "notices">;
  unstored(): readonly Unstored[];
}): Pick<CarriedScreen, "folded" | "texts" | "notices"> {
  const { folded, notices } = session.view;
  return {
    folded: [...folded].map(([id, isFolded]) => ({ id, isFolded })),
    texts: session.unstored().map(carriedText),
    notices: [...notices],
  };
}

/** A text that nobody stored: the plugin refused it, never heard of it as it is no number, or ended before it answered. */
export function carriedText({ id, type, label, isWaiting, draft: { value, cell } }: Unstored): CarriedText {
  return {
    id,
    type,
    label,
    value,
    ...(cell === undefined ? {} : { cell: { row: cell.row, column: cell.column } }),
    ...(isWaiting ? { isWaiting } : {}),
  };
}

/** What came from the other window, for the session that goes on here. */
export function leftOf({ texts, notices }: CarriedTexts): Left {
  const unstored = texts.map(
    ({ id, type, label, value, cell, isWaiting = false }): Unstored => ({
      id,
      type,
      label,
      draft: { value, ...(cell === undefined ? {} : { cell: { table: id, ...cell } }) },
      mayReturn: true,
      isWaiting,
    }),
  );
  return { view: { notices }, unstored: () => unstored };
}
