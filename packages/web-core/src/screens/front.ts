import { SCREEN_ROOT, type ScreenElement, type ScreenElementOf } from "@fdash-app/contracts";
import { areaOf, arranged, isCovered } from "./arrangement.ts";
import { childrenOf, elementOf, type ScreenDescription } from "./description.ts";
import { standBeside } from "./room.ts";
import type { ScreenView } from "./screen-view.ts";

/** What decides which parts of a screen are drawn. */
export interface FrontRoom {
  /** The width of the tab in rem. */
  readonly widthInRem: number;
  /** Sections the user folded or opened. */
  readonly folded: ScreenView["folded"];
}

/**
 * What keys may act on. An element that is not drawn (in a folded section, in closed details of a narrow tab, in `empty` of a table with rows) is in neither set, so a key
 * passes it over; one that is covered keeps its keys and does nothing.
 */
export interface ScreenFront {
  /** The elements that are drawn and not covered, in the order they are read. */
  readonly ids: ReadonlySet<string>;
  /** Those that something lies over: a dialog, or details. The footer counts too, which goes as its buttons mean what is covered. */
  readonly covered: ReadonlySet<string>;
  /** Those that would be in front if the sections around them were not folded. */
  readonly foldedAway: ReadonlySet<string>;
  /** The one button of the whole screen that is drawn as the main one, and that `done` presses. */
  readonly primary: string | undefined;
  /** The cards that the keys 1 to 9 choose from. */
  readonly numbered: string | undefined;
}

type Ids = readonly string[];

/** The one place that says what is in front: the open dialog, else the details that lie over the screen, else the screen. */
export function frontOf(screen: ScreenDescription, room: FrontRoom): ScreenFront {
  const { dialog, covering } = arranged(screen);
  const root = elementOf(screen, SCREEN_ROOT, "screen")?.children ?? [];
  const over = dialog ?? covering.at(-1);
  const all = new Set<string>();
  const add = (ids: Ids, found: Set<string>, partsOf: (element: ScreenElement) => Ids) => {
    for (const id of ids) {
      const element = screen.elements.get(id);
      if (element === undefined) continue;
      found.add(id);
      add(partsOf(element), found, partsOf);
    }
  };
  add(root, all, (element) => drawnIn(element, room));
  // In a narrow tab open details lie over what they belong to, and the footer of the screen goes.
  const isFooterAway = over === undefined && isCovered(screen, room.widthInRem);
  const inFront = root.filter((id) => !isFooterAway || elementOf(screen, id, "footer") === undefined);
  const frontWith = (opens: boolean) => {
    const found = new Set<string>();
    add(over === undefined ? inFront : [over], found, (element) => {
      if (opens && element.type === "section") return childrenOf(element);
      const isUnderDetails = element.type === "split" && !standBeside(room.widthInRem);
      return isUnderDetails && element.details?.open === true
        ? childrenOf({ ...element, main: [] })
        : drawnIn(element, room);
    });
    return found;
  };
  const ids = frontWith(false);
  const [details, end] = [inDetails(screen, root), endOf(screen, root)];
  const first = (find: typeof primaryIn, places: readonly Ids[]) =>
    (dialog === undefined ? places : [[dialog]])
      .map((place) => find(screen, place, ids))
      .find((id) => id !== undefined);
  return {
    ids,
    covered: new Set([...all].filter((id) => !ids.has(id))),
    foldedAway: new Set([...frontWith(true)].filter((id) => !ids.has(id))),
    primary: first(primaryIn, [details, end, root]),
    numbered: first(cardsIn, [details, root]),
  };
}

/** What of an element is drawn inside it. */
function drawnIn(element: ScreenElement, room: FrontRoom): Ids {
  if (element.type === "section" && isFolded(element, room)) return element.actions ?? [];
  if (element.type === "table") return element.rowCount === 0 ? childrenOf(element) : (element.menu ?? []);
  const showsMain =
    !standBeside(room.widthInRem) && element.type === "split" && element.details?.open !== true;
  return showsMain ? element.main : childrenOf(element);
}

/** The panel that Escape closes when nothing else takes it: the last one in front, as the others stand before it. */
export const panelInFront = (screen: ScreenDescription, { ids }: ScreenFront): string | undefined =>
  [...ids].findLast((id) => elementOf(screen, id, "panel") !== undefined);

/** Whether only the title of a section is drawn, with the buttons at it. */
export const isFolded = (
  { id, collapsed }: Pick<ScreenElementOf<"section">, "id" | "collapsed">,
  { widthInRem, folded }: FrontRoom,
): boolean =>
  collapsed !== undefined &&
  (folded.get(id) ?? (collapsed === "yes" || (collapsed === "auto" && !standBeside(widthInRem))));

/** The footer and the bars at the end of the screen. */
const endOf = (screen: ScreenDescription, ids: Ids): Ids => [
  ...ids.filter((id) => elementOf(screen, id, "footer") !== undefined),
  ...areaOf(screen, ids, "screen").bottom,
];

/** What is in the details: those over the screen, else those beside something. */
function inDetails(screen: ScreenDescription, ids: Ids): Ids {
  const over = ids.findLast((id) => elementOf(screen, id, "details") !== undefined);
  if (over !== undefined) return [over];
  for (const id of ids) {
    const element = screen.elements.get(id);
    if (element?.type === "split") return element.details?.children ?? [];
    if (element?.type !== "row" && element?.type !== "column") continue;
    const inside = inDetails(screen, element.children);
    if (inside.length > 0) return inside;
  }
  return [];
}

function cardsIn(screen: ScreenDescription, ids: Ids, among: ReadonlySet<string>): string | undefined {
  for (const id of ids) {
    const element = screen.elements.get(id);
    if (element === undefined || !among.has(id)) continue;
    if (element.type === "cards") return element.disabled === true ? undefined : id;
    const inside = cardsIn(screen, childrenOf(element), among);
    if (inside !== undefined) return inside;
  }
  return undefined;
}

/** Where a main button may stand: one in the menu of a table does not show, and is pressed only there and by its shortcut. */
const outsideMenus = (element: ScreenElement): Ids =>
  element.type === "table" ? childrenOf({ ...element, menu: [] }) : childrenOf(element);

function primaryIn(screen: ScreenDescription, ids: Ids, among: ReadonlySet<string>): string | undefined {
  for (const id of ids) {
    const element = screen.elements.get(id);
    if (element === undefined || !among.has(id)) continue;
    if (element.type === "button" && element.style === "primary") return id;
    const inside = primaryIn(screen, outsideMenus(element), among);
    if (inside !== undefined) return inside;
  }
  return undefined;
}

/**
 * The button that Enter in a field presses: the main one of the nearest part around it that shows one, and of nothing outside a dialog or
 * of details that lie over the screen. `undefined` when there is none, or when it cannot be pressed or is covered.
 */
export function buttonOfEnter(
  screen: ScreenDescription,
  field: string,
  { ids, covered }: ScreenFront,
): string | undefined {
  const parents = parentsOf(screen);
  for (let at = parents.get(field); at !== undefined; at = parents.get(at)) {
    const element = screen.elements.get(at);
    const inside = element === undefined ? [] : outsideMenus(element);
    const button = primaryIn(screen, inside, ids);
    if (button !== undefined) return isPressable(screen, button) ? button : undefined;
    // Not one further away instead: it means something else.
    if (primaryIn(screen, inside, new Set([...ids, ...covered])) !== undefined) return undefined;
    const isCover = element?.type === "details" && parents.get(at) === SCREEN_ROOT;
    if (element?.type === "dialog" || isCover) return undefined;
  }
  return undefined;
}

export function isPressable(screen: ScreenDescription, id: string): boolean {
  const button = elementOf(screen, id, "button");
  return button !== undefined && button.disabled !== true && button.busy !== true;
}

function parentsOf({ elements }: ScreenDescription): ReadonlyMap<string, string> {
  const parents = new Map<string, string>();
  for (const element of elements.values()) for (const id of childrenOf(element)) parents.set(id, element.id);
  return parents;
}
