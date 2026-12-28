import { SCREEN_ROOT, type ScreenElement } from "@fdash-app/contracts";
import { childrenOf, elementOf, type ScreenDescription } from "./description.ts";
import { type BorderPlace, bordersAmong } from "./movable-borders.ts";
import { showsNotes, standBeside } from "./room.ts";
import { type SizedPart, sizeOf } from "./row-room.ts";

/**
 * How the parts beside each other stand (ADR-0050): the author gives a list, and fdash makes bars of buttons and a grid of
 * fields from it. Every user interface arranges a screen by these functions, so it reads the same on all of them.
 */
export type Block =
  /** `fills`: it takes the height that is left. */
  | { readonly kind: "one"; readonly id: string; readonly fills: boolean }
  /** A border between the two parts beside it, which the user may move. */
  | { readonly kind: "splitter"; readonly id: string }
  /** Buttons and links that follow each other: a bar. */
  | { readonly kind: "buttons"; readonly ids: readonly string[] }
  /** Fields that follow each other: a grid with as many columns as fit. */
  | { readonly kind: "fields"; readonly ids: readonly string[] };

const RUN_OF: Partial<Record<ScreenElement["type"], "buttons" | "fields">> = {
  button: "buttons",
  link: "buttons",
  textField: "fields",
  select: "fields",
  checkbox: "fields",
};

/**
 * Where a list of parts stands. `screen`: the screen itself or a side of its split, where a table takes the height that is left when
 * nothing comes after it, and is as high as its rows otherwise. `area`: a part with a height of its own, where a table always takes
 * what is left. `flow`: among others, where everything is as high as what is in it.
 */
export type BlocksPlace = "screen" | "area" | "flow";

/** `details` of the screen itself lie over it. */
const ELSEWHERE: ReadonlySet<ScreenElement["type"]> = new Set(["footer", "dialog", "details"]);

export function blocksOf(
  screen: ScreenDescription,
  ids: readonly string[],
  place: BlocksPlace,
): readonly Block[] {
  const blocks: Block[] = [];
  const last = ids.findLast((id) => !ELSEWHERE.has(screen.elements.get(id)?.type ?? "footer"));
  const isFilling = (id: string) => {
    if (place === "flow") return false;
    return place === "screen" && elementOf(screen, id, "table") !== undefined
      ? id === last
      : fills(screen, id);
  };
  const hasBorder = (id: string | undefined) =>
    place !== "flow" && MOVABLE.has(screen.elements.get(id ?? "")?.type ?? "splitter");
  const borders = new Set(
    ids.filter(
      (id, at) =>
        elementOf(screen, id, "splitter") !== undefined && hasBorder(ids[at - 1]) && hasBorder(ids[at + 1]),
    ),
  );
  for (const [at, id] of ids.entries()) {
    const element = screen.elements.get(id);
    if (element?.type === "splitter") {
      if (borders.has(id)) blocks.push({ kind: "splitter", id });
      continue;
    }
    // Something this fdash does not know, or that stands elsewhere.
    if (element === undefined || ELSEWHERE.has(element.type)) continue;
    const isAtBorder = borders.has(ids[at - 1] ?? "") || borders.has(ids[at + 1] ?? "");
    const kind = RUN_OF[element.type];
    const before = blocks.at(-1);
    if (kind === undefined || isLong(element))
      blocks.push({ kind: "one", id, fills: isFilling(id) || isAtBorder });
    else if (before?.kind === kind) blocks[blocks.length - 1] = { kind, ids: [...before.ids, id] };
    else blocks.push({ kind, ids: [id] });
  }
  return blocks;
}

/** What may stand beside a splitter in a column: parts with a height of their own that scroll by themselves. */
const MOVABLE: ReadonlySet<ScreenElement["type"]> = new Set(["row", "column", "table"]);

/** The least height of a part that the user makes smaller, unless the author says so. */
const LEAST_DOWN = 6;

/** The parts of a column that share its height, and the borders among them that can be moved. */
export function heightsIn(
  screen: ScreenDescription,
  blocks: readonly Block[],
): { readonly parts: readonly SizedPart[]; readonly borders: readonly BorderPlace[] } {
  const standing = blocks.flatMap((block) =>
    block.kind === "splitter" || (block.kind === "one" && block.fills)
      ? (screen.elements.get(block.id) ?? [])
      : [],
  );
  const parts = standing.flatMap((element) =>
    element.type === "splitter" ? [] : [{ id: element.id, ...sizeOf(element, LEAST_DOWN) }],
  );
  return { parts, borders: bordersAmong(standing, parts) };
}

/** Whether a part takes the height that is left: something in it can use any, or the author gave it a share. */
export function fills(screen: ScreenDescription, id: string): boolean {
  const element = screen.elements.get(id);
  if (element === undefined) return false;
  if (element.type !== "row" && element.type !== "column") return FILLING.has(element.type);
  if (element.shares !== undefined) return true;
  // In a row these only take width.
  const inside = element.type === "column" ? element.children : partsBeside(screen, element.children);
  return inside.some((one) => fills(screen, one));
}

const FILLING: ReadonlySet<ScreenElement["type"]> = new Set([
  "table",
  "split",
  "details",
  "spacer",
  "splitter",
]);
const partsBeside = (screen: ScreenDescription, ids: readonly string[]) =>
  ids.filter((id) => !["spacer", "splitter"].includes(screen.elements.get(id)?.type ?? "spacer"));

/** Parts below each other in a height of their own. */
export interface Area {
  /** Always in sight above what scrolls, and below it. */
  readonly top: readonly string[];
  readonly blocks: readonly Block[];
  readonly bottom: readonly string[];
}

const IN_SIGHT: ReadonlySet<ScreenElement["type"]> = new Set(["bar", "line", "panel"]);

/** Bars, lines and panels at the two ends stay in sight, and so do the banners above such a bar. */
export function areaOf(screen: ScreenDescription, all: readonly string[], place: "screen" | "area"): Area {
  const typeOf = (id: string) => screen.elements.get(id)?.type;
  const ids = all.filter((id) => !ELSEWHERE.has(typeOf(id) ?? "footer"));
  const stays = (id: string) => IN_SIGHT.has(typeOf(id) ?? "footer");
  const firstOther = ids.findIndex((id) => !stays(id) && typeOf(id) !== "banner");
  const leading = firstOther === -1 ? ids : ids.slice(0, firstOther);
  const top = leading.slice(0, leading.findLastIndex(stays) + 1);
  const rest = ids.slice(top.length);
  const end = rest.findLastIndex((id) => !stays(id)) + 1;
  return { top, blocks: blocksOf(screen, rest.slice(0, end), place), bottom: rest.slice(end) };
}

export const idsOfBlocks = (blocks: readonly Block[]): readonly string[] =>
  blocks.flatMap((block) => ("ids" in block ? block.ids : [block.id]));

/** A text of several lines wants the whole width. */
const isLong = (element: ScreenElement) => element.type === "textField" && element.multiline === true;

export interface ArrangedScreen extends Area {
  readonly footer: string | undefined;
  /** The dialog in front of everything: the last one described. */
  readonly dialog: string | undefined;
  /** The details that lie over the screen, the last one in front. */
  readonly covering: readonly string[];
  /** The one button of the whole screen that is drawn as the main one. */
  readonly primary: string | undefined;
}

export function arranged(screen: ScreenDescription): ArrangedScreen {
  const ids = elementOf(screen, "root", "screen")?.children ?? [];
  const last = (type: "footer" | "dialog") => ids.findLast((id) => screen.elements.get(id)?.type === type);
  const dialog = last("dialog");
  return {
    ...areaOf(screen, ids, "screen"),
    footer: last("footer"),
    dialog,
    covering: ids.filter((id) => screen.elements.get(id)?.type === "details"),
    primary: primaryNow(screen, ids, dialog),
  };
}

/** One main button at a time: of the open dialog, else of the details, else of the end of the screen, else of the rest. */
function primaryNow(screen: ScreenDescription, ids: readonly string[], dialog: string | undefined) {
  if (dialog !== undefined) return primaryIn(screen, [dialog]);
  const footers = ids.filter((id) => screen.elements.get(id)?.type === "footer");
  const atEnd = [...footers, ...areaOf(screen, ids, "screen").bottom];
  return primaryIn(screen, inDetails(screen, ids)) ?? primaryIn(screen, atEnd) ?? primaryIn(screen, ids);
}

/** What is in the details that are in front: those over the screen, else those beside something. */
function inDetails(screen: ScreenDescription, ids: readonly string[]): readonly string[] {
  const over = ids.findLast((id) => screen.elements.get(id)?.type === "details");
  if (over !== undefined) return [over];
  for (const id of ids) {
    const element = screen.elements.get(id);
    if (element?.type === "details") return [id];
    if (element?.type === "split") return element.details?.children ?? [];
    if (element?.type !== "row" && element?.type !== "column") continue;
    const inside = inDetails(screen, element.children);
    if (inside.length > 0) return inside;
  }
  return [];
}

/** The details lie over the rest of the screen: its footer is not shown either, as its buttons mean what is covered. */
export function isCovered(screen: ScreenDescription, widthInRem: number): boolean {
  const ids = elementOf(screen, "root", "screen")?.children ?? [];
  return (
    ids.some((id) => screen.elements.get(id)?.type === "details") ||
    (!standBeside(widthInRem) && ids.some((id) => elementOf(screen, id, "split")?.details?.open === true))
  );
}

/** The texts and the buttons of a footer; the quiet texts are left out in a narrow tab. */
export function footerParts(
  screen: ScreenDescription,
  footer: string,
  widthInRem: number,
): { readonly texts: readonly string[]; readonly buttons: readonly string[]; readonly isNarrow: boolean } {
  const parts = (elementOf(screen, footer, "footer")?.children ?? []).flatMap(
    (id) => screen.elements.get(id) ?? [],
  );
  const isNote = (part: ScreenElement) => part.type === "text" && part.style === "quiet";
  const isNarrow = !showsNotes(widthInRem);
  const texts = parts.filter((part) => part.type !== "button" && !(isNarrow && isNote(part)));
  return {
    texts: texts.map(({ id }) => id),
    buttons: parts.filter(({ type }) => type === "button").map(({ id }) => id),
    isNarrow,
  };
}

/** The cards that the keys 1 to 9 choose from: the first ones of the open dialog, else of the details, else of the screen. */
export function numberedCards(screen: ScreenDescription): string | undefined {
  const ids = elementOf(screen, "root", "screen")?.children ?? [];
  const { dialog } = arranged(screen);
  if (dialog !== undefined) return cardsIn(screen, [dialog]);
  return cardsIn(screen, inDetails(screen, ids)) ?? cardsIn(screen, ids);
}

function cardsIn(screen: ScreenDescription, ids: readonly string[]): string | undefined {
  for (const id of ids) {
    const element = screen.elements.get(id);
    if (element?.type === "cards") return element.disabled === true ? undefined : id;
    const inside = element === undefined ? undefined : cardsIn(screen, childrenOf(element));
    if (inside !== undefined) return inside;
  }
  return undefined;
}

function primaryIn(screen: ScreenDescription, ids: readonly string[]): string | undefined {
  for (const id of ids) {
    const element = screen.elements.get(id);
    if (element === undefined) continue;
    if (element.type === "button" && element.style === "primary") return id;
    const inside = primaryIn(screen, childrenOf(element));
    if (inside !== undefined) return inside;
  }
  return undefined;
}

/**
 * The button that Enter in a field presses: the main one of the nearest part around it, and of nothing outside a dialog or of
 * details that lie over the screen.
 * `undefined` when there is none, or when it cannot be pressed.
 */
export function buttonOfEnter(screen: ScreenDescription, field: string): string | undefined {
  const parents = parentsOf(screen);
  for (let at = parents.get(field); at !== undefined; at = parents.get(at)) {
    const element = screen.elements.get(at);
    const button = element === undefined ? undefined : primaryIn(screen, childrenOf(element));
    if (button !== undefined) return isPressable(screen, button) ? button : undefined;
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
