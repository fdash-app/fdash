/** The texts this window has open. Those behind other tabs keep their place, search and selection, the last few of them. */

import { PageLayout } from "../../infrastructure/text-logic/page-layout.ts";
import { TextSession, type TextSessionOptions } from "./text-session.ts";

const MOST = 4;

export interface OpenText {
  readonly key: string;
  readonly layout: PageLayout;
  readonly session: TextSession;
}

/** The one used last is the last one. */
const texts = new Map<string, OpenText>();

/** Opens the text of a tab, or takes it up again, to be drawn in the document. */
export async function openText(
  tabId: string,
  key: string,
  options: Omit<TextSessionOptions, "layout">,
): Promise<OpenText> {
  const kept = texts.get(tabId);
  texts.delete(tabId);
  if (kept?.key === key) {
    kept.session.logic.setOptions(options.options);
    texts.set(tabId, kept);
    return kept;
  }
  kept?.session.end();
  const layout = new PageLayout(document);
  const text = { key, layout, session: await TextSession.start({ ...options, layout }) };
  texts.set(tabId, text);
  for (const [other, { session }] of texts) {
    if (texts.size <= MOST) break;
    session.end();
    texts.delete(other);
  }
  return text;
}
