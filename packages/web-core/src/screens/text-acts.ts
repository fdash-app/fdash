import type { ScreenElement, ScreenKeyAct, ScreenTextEditNews } from "@fdash-app/contracts";
import type { ScreenDescription } from "./description.ts";

type Editing = Extract<ScreenTextEditNews, { lineEnd: string }>;

/** What does nothing while there is nothing to save, to undo, to write in another encoding or to replace. */
const HAS_USE: Partial<Record<ScreenKeyAct["do"], (facts: Editing) => boolean>> = {
  save: ({ isChanged }) => isChanged === true,
  undo: ({ canUndo }) => canUndo === true,
  redo: ({ canRedo }) => canRedo === true,
  toUtf8: ({ encoding }) => encoding !== "utf-8",
  replace: ({ search }) => search !== undefined && search.state !== "notFound",
  replaceAll: ({ search }) => search !== undefined && search.state !== "notFound",
};

/** What a button can do now with the text that a view edits; nothing until the text is there. */
export const usefulActs = (news: ScreenTextEditNews | undefined): readonly ScreenKeyAct["do"][] =>
  news?.state !== "editing"
    ? []
    : Object.entries(HAS_USE).flatMap(([act, hasUse]) => (hasUse(news) ? [act as ScreenKeyAct["do"]] : []));

/** What can be done now, by the views of the texts that are drawn. */
export type UsefulActs = Readonly<Record<number, readonly ScreenKeyAct["do"][]>>;

/**
 * The screen with every button disabled that would do nothing with the text it edits. fdash knows that at once, and also while the plugin
 * is away, so the plugin says nothing of it.
 */
export function withTextActs(screen: ScreenDescription, useful: UsefulActs): ScreenDescription {
  const edited = new Set<number>();
  for (const element of screen.elements.values()) if (element.type === "textEdit") edited.add(element.view);
  if (edited.size === 0) return screen;
  const isOff = (element: ScreenElement) => {
    if (element.type !== "button" || element.act === undefined || element.disabled === true) return false;
    const { view, do: act } = element.act;
    return edited.has(view) && HAS_USE[act] !== undefined && useful[view]?.includes(act) !== true;
  };
  const off = [...screen.elements.values()].filter(isOff);
  if (off.length === 0) return screen;
  const elements = new Map(screen.elements);
  for (const element of off) elements.set(element.id, { ...element, disabled: true } as ScreenElement);
  return { ...screen, elements };
}
