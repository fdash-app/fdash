/** The texts this window has open. Those behind other tabs keep their place, search and selection, the last few of them. */

import { PageMeasure } from "../../infrastructure/text-logic/page-measure.ts";
import { TextSession, type TextSessionOptions } from "./text-session.ts";

const MOST = 4;

export interface OpenText {
  readonly key: string;
  readonly measure: PageMeasure;
  readonly session: TextSession;
}

/** The one used last is the last one. */
const texts = new Map<string, OpenText>();

/** Opens the text of a tab, or takes it up again, to be drawn with the font of `place`. */
export async function openText(
  tabId: string,
  key: string,
  place: HTMLElement,
  options: Omit<TextSessionOptions, "measure">,
): Promise<OpenText> {
  const kept = texts.get(tabId);
  texts.delete(tabId);
  if (kept?.key === key) {
    if (kept.measure.moveTo(place)) kept.session.logic.fontsChanged();
    kept.session.logic.setOptions(options.options);
    texts.set(tabId, kept);
    kept.session.resume();
    return kept;
  }
  kept?.session.end();
  const measure = new PageMeasure(place);
  const text = { key, measure, session: await TextSession.start({ ...options, measure }) };
  texts.set(tabId, text);
  for (const [other, { session }] of texts) {
    if (texts.size <= MOST) break;
    session.end();
    texts.delete(other);
  }
  return text;
}
