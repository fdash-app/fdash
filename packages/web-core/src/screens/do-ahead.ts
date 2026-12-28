import type { CameAlong } from "./came-along.ts";
import type { ScreenDescription } from "./description.ts";
import { notStored, type ScreenNews } from "./notices.ts";
import { type Ahead, isThereStill, type StepsAhead, shownIn, textOf } from "./steps-ahead.ts";
import type { TypedTexts } from "./typed-texts.ts";

/** What a session takes the texts to that waited for their record. */
interface Taker {
  readonly ahead: StepsAhead;
  readonly texts: TypedTexts;
  readonly cameAlong: CameAlong;
  readonly note: (news: ScreenNews) => void;
}

/** Does what waited in `StepsAhead`, as its turn has come. A text that has no place in `screen` any more is told as not stored. */
export function doAhead(
  next: Ahead,
  screen: ScreenDescription,
  { ahead, texts, cameAlong, note }: Taker,
): void {
  if (next.kind === "step") next.run();
  else if (next.kind === "text") {
    if (isThereStill(next, screen)) texts.typeAt(screen, next);
    else note(notStored(next.element, String(next.value)));
  } else {
    const found = ahead.placeOf(next, screen, texts.drafts);
    if (found !== undefined) {
      cameAlong.add(found.id, next, shownIn(screen, texts.drafts, found.id));
      texts.typeInField(screen, found.id, found.draft.value, found.draft);
    } else if (textOf(next) !== "") note({ kind: "notStored", label: next.label, text: textOf(next) });
  }
}
