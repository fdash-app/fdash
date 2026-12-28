import type { ScreenElementOf } from "@fdash-app/contracts";
import { elementOf, type ScreenDescription } from "./description.ts";
import type { ScreenSession } from "./screen-session.ts";
import { knownRow } from "./table-view.ts";

/** Which button is pressed; one of a row of the table `id` with its `row` and `action`. */
export interface PressPlace {
  readonly id: string;
  readonly row?: string | undefined;
  readonly action?: string | undefined;
}

type Shown = Pick<ScreenElementOf<"button">, "label" | "name" | "confirm">;

/** A question before a press belongs to the drawing it was asked in: only there it is known what the user said yes to. */
export interface AskedPress {
  readonly place: PressPlace;
  readonly button: Shown;
  readonly session: ScreenSession;
  /** The version of the drawing. */
  readonly seen: number;
}

/**
 * Whether the user can still say yes: it is the same session about the same file, and the button is there, can be pressed and says and
 * asks what it did.
 * `session`: the one that shows the screen now; `undefined` while the plugin is away, when nothing is known of it.
 */
export function isAskedStill(
  { session: of, place, button, seen }: AskedPress,
  session: ScreenSession | undefined,
) {
  if (session === undefined) return true;
  if (session === of && session.shownFile.isAfter(seen)) return false;
  const now = session === of ? buttonAt(session.view.screen, place) : undefined;
  if (now === undefined || now.disabled === true || now.busy === true) return false;
  return now.label === button.label && now.name === button.name && now.confirm === button.confirm;
}

function buttonAt(screen: ScreenDescription, { id, row, action }: PressPlace) {
  if (row === undefined) return elementOf(screen, id, "button");
  return knownRow(screen, id, row)?.actions?.find((one) => one.id === action);
}
