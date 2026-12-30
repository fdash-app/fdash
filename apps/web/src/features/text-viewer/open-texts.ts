/** The texts this window has open. Those behind other tabs keep their place, search and selection, the last few of them. */

import { TextLogic } from "../../infrastructure/text-logic/text-logic.ts";
import type { ViewersView } from "../viewers/viewers-context.ts";
import { TextDrawing } from "./text-drawing.ts";
import { TextSession, type TextSessionOptions } from "./text-session.ts";

/** So many are kept, and more only while they are shown. */
const MOST = 4;

export interface OpenText {
  /** Another one for each file and each time it is opened anew. */
  readonly key: string;
  readonly drawing: TextDrawing;
  readonly session: TextSession;
}

/** Where a text is: a tab shows one, or a described screen in it several. */
export interface TextSlot {
  readonly tabId: string;
  /** Which of the texts of a screen it is. */
  readonly view?: number;
}

interface Kept extends OpenText {
  readonly tabId: string;
}

/** By their slots; the one used last is the last one. */
const texts = new Map<string, Kept>();
let unwatch: (() => void) | undefined;

const slotOf = (tabId: string, view: number | undefined) => JSON.stringify([tabId, view]);

function close(slot: string): void {
  texts.get(slot)?.session.end();
  texts.delete(slot);
}

/**
 * Ends the text that was read in this place, as it is edited there now. Going back to the reader it would be shown as it was: at its
 * old place in the text, and with what the file had before.
 */
export const closeText = ({ tabId, view }: TextSlot): void => close(slotOf(tabId, view));

/** A text ends with its tab, and its memory goes with it. */
function watch({ hasTab, onTabs }: Pick<ViewersView, "hasTab" | "onTabs">): void {
  unwatch?.();
  unwatch = onTabs(() => {
    for (const [slot, { tabId }] of texts) if (!hasTab(tabId)) close(slot);
  });
}

/** The text of a slot when it is this one, which is now the one used last. */
function takeUp(slot: string, key: string): OpenText | undefined {
  const kept = texts.get(slot);
  if (kept?.key !== key || kept.session.isEnded) return undefined;
  texts.delete(slot);
  texts.set(slot, kept);
  return kept;
}

/**
 * Opens a text of a tab, or takes it up again, to be drawn in the document. Nothing comes of it when nobody waits for it
 * any more: the tab was closed meanwhile, or shows another file.
 */
export async function openText(
  { tabId, view }: TextSlot,
  key: string,
  options: TextSessionOptions,
  tabs: Pick<ViewersView, "hasTab" | "onTabs">,
  isAwaited: () => boolean,
): Promise<OpenText | undefined> {
  const slot = slotOf(tabId, view);
  const kept = takeUp(slot, key);
  if (kept !== undefined) return kept;
  const logic = await TextLogic.start();
  if (!isAwaited()) return undefined;
  // Somebody else asked for the same one meanwhile.
  const meanwhile = takeUp(slot, key);
  if (meanwhile !== undefined) return meanwhile;
  const session = new TextSession(logic, options);
  const text = { key, tabId, session, drawing: new TextDrawing(session) };
  close(slot);
  texts.set(slot, text);
  watch(tabs);
  for (const [other, { drawing }] of texts) {
    if (texts.size <= MOST) break;
    if (other !== slot && !drawing.isShown) close(other);
  }
  return text;
}
