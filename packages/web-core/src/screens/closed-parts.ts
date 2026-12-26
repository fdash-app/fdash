import { SCREEN_ROOT, type ScreenElementOf } from "@fdash-app/contracts";
import { elementOf, type ScreenDescription } from "./description.ts";

/**
 * What lies over the screen and the user closed, by the message that said so: a dialog by its id, details that cover the list by
 * their record. fdash closes them itself, so what the user does next reaches what they see then, whenever the plugin answers;
 * and a plugin that does not take them away must not keep the user in them.
 */
export type ClosedParts = ReadonlyMap<string, number>;

/** What a `dismiss` of this element closes. */
export const closedBy = (screen: ScreenDescription, id: string): string | undefined =>
  elementOf(screen, id, "dialog")?.id ?? elementOf(screen, id, "split")?.details?.record;

/** The screen without what the user closed. */
export function withoutClosed(screen: ScreenDescription, closed: ClosedParts): ScreenDescription {
  if (closed.size === 0) return screen;
  const elements = new Map(screen.elements);
  for (const element of screen.elements.values())
    if (element.type === "split") elements.set(element.id, uncovered(element, closed));
  const root = elementOf(screen, SCREEN_ROOT, "screen");
  const isClosed = (id: string) => closed.has(id) && elementOf(screen, id, "dialog") !== undefined;
  if (root !== undefined)
    elements.set(SCREEN_ROOT, { ...root, children: root.children.filter((id) => !isClosed(id)) });
  return { ...screen, elements };
}

/** The details stay described: they stand beside the list as soon as there is room. */
function uncovered(split: ScreenElementOf<"split">, closed: ClosedParts): ScreenElementOf<"split"> {
  if (split.details?.open !== true || !closed.has(split.details.record)) return split;
  const { open: _, ...details } = split.details;
  return { ...split, details };
}

/**
 * Those that stay closed after an update. One that went is forgotten, so it shows when it comes back; and so is one that is still
 * described after the plugin answered something the user pressed later (`pressed`), as that may have opened it again. While the
 * plugin still works on closing a dialog (`busy`) it is on its way out.
 */
export function stillClosed(
  closed: ClosedParts,
  screen: ScreenDescription,
  { pressed, answers }: { readonly pressed: number; readonly answers: number },
): ClosedParts {
  if (closed.size === 0) return closed;
  const covering = new Set(
    [...screen.elements.values()].flatMap((one) =>
      one.type === "split" && one.details?.open === true ? [one.details.record] : [],
    ),
  );
  return new Map(
    [...closed].filter(([what, n]) => {
      const dialog = elementOf(screen, what, "dialog");
      if (dialog === undefined && !covering.has(what)) return false;
      return dialog?.busy === true || !(pressed > n && answers >= pressed);
    }),
  );
}
