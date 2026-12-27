import type { ScreenMessage } from "@fdash-app/contracts";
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

/** What was typed or pasted with a message that did not reach the plugin. */
export function lostWith(message: ScreenMessage, { elements }: ScreenDescription): ScreenNews | undefined {
  const isTyped = message.type === "change" || message.type === "edit";
  if (!isTyped && message.type !== "paste") return undefined;
  const text = message.type === "paste" ? pastedText(message.lines) : String(message.value);
  return { kind: "notStored", label: labelOf(elements.get(message.id)), text };
}

/** The newest are what the user can still act on. */
const MOST = 10;

export const withNews = (
  notices: readonly ScreenNotice[],
  n: number,
  news: ScreenNews,
): readonly ScreenNotice[] => [...notices, { ...news, n }].slice(-MOST);
