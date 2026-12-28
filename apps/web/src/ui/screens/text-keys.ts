import type { KeyboardEvent } from "react";
import type { OpenText } from "../../features/text-viewer/open-texts.ts";
import { textChord } from "../text-viewer/text-chord.ts";

const COPIES: ReadonlySet<string> = new Set(["Ctrl+C", "Ctrl+Insert"]);
const SIDEWAYS = /^Arrow(Left|Right)$/;
/** What a button does with the key itself. */
const RUNS_BUTTON = /(^|\+)(Enter|NumpadEnter|Space)$/;

/**
 * Hands a key to a text; what is not the text's goes on to the app. The browser scrolls what has the focus or, where that
 * cannot go on, what is around it, which on a phone are the tabs: so it is left to do so only up and down in the text itself.
 */
function hand({ session, drawing }: OpenText, event: KeyboardEvent, isInText: boolean): void {
  const chord = event.nativeEvent.isComposing ? undefined : textChord(event.nativeEvent);
  if (chord === undefined) return;
  // The browser copies the text; the app would copy the files that are marked in a list.
  if (COPIES.has(chord)) event.stopPropagation();
  const done = session.key(chord);
  if (done === "notMine") return;
  event.stopPropagation();
  if (done === "scroll") {
    if (isInText && !SIDEWAYS.test(chord)) return;
    drawing.scrollBy(chord);
  }
  event.preventDefault();
}

export const handToText = (text: OpenText, event: KeyboardEvent): void => hand(text, event, true);

/** The same for a key pressed on a button beside the text, which keeps those that press it. */
export function handFromButton(text: OpenText, event: KeyboardEvent): void {
  if (!RUNS_BUTTON.test(textChord(event.nativeEvent) ?? "")) hand(text, event, false);
}
