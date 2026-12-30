import { SCREEN_LIMITS, SCREEN_ROOT, type ScreenElement } from "@fdash-app/contracts";
import { childrenOf, type ScreenDescription } from "./description.ts";

type Elements = Pick<ScreenDescription, "elements">;

/** What an element holds, itself included, and how many levels it takes. */
interface Held {
  readonly ids: ReadonlySet<string>;
  readonly levels: number;
}

/**
 * Why a description cannot be drawn, though each of its elements is right by itself: whoever walks from an element to those
 * inside it has to come to an end, and to each of them once. The two arrangements of a `byRoom` are never drawn together, so an
 * element may stand in both.
 */
export function structureProblem({ elements }: Elements): string | undefined {
  if (elements.size > SCREEN_LIMITS.elements)
    return `It has ${elements.size} elements, and ${SCREEN_LIMITS.elements} are the most`;
  const known = new Map<string, Held>();
  const open = new Set<string>();
  let problem: string | undefined;
  const heldBy = (id: string): Held => {
    const before = known.get(id);
    if (before !== undefined) return before;
    const element = elements.get(id);
    // The screen itself leads into this ring, so that is another place.
    if (open.has(id))
      problem ??= `The element '${id}' stands ${open.has(SCREEN_ROOT) ? "in more than one place" : "inside itself"}`;
    if (element === undefined || open.has(id)) return { ids: new Set([id]), levels: 1 };
    open.add(id);
    // Two elements with one view would scroll and search the same text.
    const isText = element.type === "textView" || element.type === "textEdit";
    const ids = new Set(isText ? [id, `textView ${element.view}`] : [id]);
    let levels = 0;
    for (const together of drawnTogether(element)) {
      const here = new Set([id]);
      for (const child of together) {
        const held = heldBy(child);
        levels = Math.max(levels, held.levels);
        for (const one of held.ids) {
          if (here.has(one)) problem ??= `The element '${one}' stands in more than one place`;
          here.add(one);
          ids.add(one);
        }
      }
    }
    open.delete(id);
    const held = { ids, levels: levels + 1 };
    known.set(id, held);
    return held;
  };
  // Also those that nothing leads to: a ring is one of them.
  for (const id of [SCREEN_ROOT, ...elements.keys()]) {
    const { levels } = heldBy(id);
    if (problem !== undefined) return problem;
    if (levels > SCREEN_LIMITS.depth + 1)
      return `Its elements lie more than ${SCREEN_LIMITS.depth} levels deep`;
  }
  return undefined;
}

const drawnTogether = (element: ScreenElement): readonly (readonly string[])[] =>
  element.type === "byRoom" ? [element.wide, element.narrow] : [childrenOf(element)];
