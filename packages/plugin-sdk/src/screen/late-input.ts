import type { ScreenUserMessage } from "@fdash-app/contracts";
import type { AuthorAdvice } from "./author-advice.ts";
import type { Description } from "./description.ts";
import { type ElementAges, isHeld } from "./element-ages.ts";
import type { HandlerRuns } from "./handler-runs.ts";
import { IS_INPUT, placeOf, typedIn } from "./message-places.ts";

interface Around {
  readonly told: Description | undefined;
  readonly ages: ElementAges;
  readonly runs: HandlerRuns;
  readonly advice: AuthorAdvice;
}

/** What the user did to something that is about another file, or another element, by now: it does not count, and they hear of it. */
export function cameTooLate(
  message: ScreenUserMessage,
  drawing: Description,
  { told, ages, runs, advice }: Around,
): boolean {
  runs.saw(message.seen);
  if (ages.isForFileBefore(message, drawing)) {
    // The place is about the next file by now.
    if (ages.isNews(message)) runs.refuse(undefined, message.seen, typedIn(message, drawing));
    return true;
  }
  if (!ages.isAnother(message, told, drawing)) return false;
  if (isHeld(message) || !IS_INPUT.has(message.type) || ages.isRepeated(message)) return true;
  const place = placeOf(message, drawing);
  if (place !== undefined && runs.isBusy(place)) return true;
  // What was typed for another field must not stand in this one.
  const isSame = message.type !== "change" && drawing.isRelabelled(message.id, told);
  runs.refuse(isSame ? place : undefined, message.seen, typedIn(message, told));
  advice.relabelled(message.id, told, drawing);
  return true;
}
