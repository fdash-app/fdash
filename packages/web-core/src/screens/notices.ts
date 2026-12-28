import type { ScreenElement, ScreenMessage } from "@fdash-app/contracts";
import { labelOf, type ScreenDescription } from "./description.ts";
import type { DraftProblem } from "./drafts.ts";
import { pastedText } from "./pastes.ts";

/** Something fdash itself has to tell about the screen; the user interface says it in the user's language. */
export type ScreenNotice = { readonly n: number } & ScreenNews;

export type ScreenNews =
  /** What was typed into `label` never reached the plugin, and the field is gone. */
  | {
      readonly kind: "notStored";
      readonly label: string;
      readonly text: string;
      readonly problem?: DraftProblem | undefined;
    }
  /** The screen ended because of something it did, and was opened again. */
  | { readonly kind: "openedAgain"; readonly reason: string }
  /** Only the first `taken` of the pasted lines counted. */
  | { readonly kind: "pasteCut"; readonly taken: number; readonly lines: number };

/** The user began the screen anew, and what it remembers could not be forgotten. */
export interface NotForgotten {
  readonly kind: "notForgotten";
  readonly reason: string;
}

/** What was typed or pasted with a message that did not reach the plugin. */
export function lostWith(message: ScreenMessage, { elements }: ScreenDescription): ScreenNews | undefined {
  // A number is the place of a border, which goes back where it was.
  const isTyped = message.type === "edit" || (message.type === "change" && typeof message.value !== "number");
  if (!isTyped && message.type !== "paste") return undefined;
  const text = message.type === "paste" ? pastedText(message.lines) : String(message.value);
  return notStored(elements.get(message.id), text);
}

/** What was typed for an element cannot be stored any more. */
export const notStored = (element: ScreenElement | undefined, text: string): ScreenNews => ({
  kind: "notStored",
  label: labelOf(element),
  text,
});

/** The newest are what the user can still act on. */
const MOST = 10;

export const withNews = (
  notices: readonly ScreenNotice[],
  n: number,
  news: ScreenNews,
): readonly ScreenNotice[] => [...notices, { ...news, n }].slice(-MOST);
