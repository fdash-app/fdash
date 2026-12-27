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

/** The one used last is the last one. */
const texts = new Map<string, OpenText>();
let unwatch: (() => void) | undefined;

function close(tabId: string): void {
  texts.get(tabId)?.session.end();
  texts.delete(tabId);
}

/** A text ends with its tab, and its memory goes with it. */
function watch({ hasTab, onTabs }: Pick<ViewersView, "hasTab" | "onTabs">): void {
  unwatch?.();
  unwatch = onTabs(() => {
    for (const tabId of texts.keys()) if (!hasTab(tabId)) close(tabId);
  });
}

/**
 * Opens the text of a tab, or takes it up again, to be drawn in the document. Nothing comes of it when nobody waits for it
 * any more: the tab was closed meanwhile, or shows another file.
 */
export async function openText(
  tabId: string,
  key: string,
  options: TextSessionOptions,
  tabs: Pick<ViewersView, "hasTab" | "onTabs">,
  isAwaited: () => boolean,
): Promise<OpenText | undefined> {
  const kept = texts.get(tabId);
  if (kept?.key === key && !kept.session.isEnded) {
    texts.delete(tabId);
    texts.set(tabId, kept);
    return kept;
  }
  const logic = await TextLogic.start();
  if (!isAwaited()) return undefined;
  const session = new TextSession(logic, options);
  const text = { key, session, drawing: new TextDrawing(session) };
  close(tabId);
  texts.set(tabId, text);
  watch(tabs);
  for (const [other, { drawing }] of texts) {
    if (texts.size <= MOST) break;
    if (other !== tabId && !drawing.isShown) close(other);
  }
  return text;
}
