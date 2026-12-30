import type { ScreenElement } from "@fdash-app/contracts";
import { childrenOf, elementOf, type ScreenDescription } from "./description.ts";
import { type BorderPlace, bordersAmong } from "./movable-borders.ts";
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
 * Where a list of parts stands. `screen`: the screen itself, where a table takes the height that is left when
 * nothing comes after it, and is as high as its rows otherwise. `area`: a part with a height of its own, where a table always takes
 * what is left. `flow`: among others, where everything is as high as what is in it.
 */
export type BlocksPlace = "screen" | "area" | "flow";

/** `details` of the screen itself lie over it. */
const ELSEWHERE: ReadonlySet<ScreenElement["type"]> = new Set(["dialog", "details"]);

export function blocksOf(
  screen: ScreenDescription,
  ids: readonly string[],
  place: BlocksPlace,
): readonly Block[] {
  const blocks: Block[] = [];
  const last = ids.findLast((id) => !ELSEWHERE.has(screen.elements.get(id)?.type ?? "dialog"));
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
const MOVABLE: ReadonlySet<ScreenElement["type"]> = new Set([
  "row",
  "column",
  "table",
  "textView",
  "textEdit",
]);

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
  "textView",
  "textEdit",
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

const IN_SIGHT: ReadonlySet<ScreenElement["type"]> = new Set(["bar", "menu", "line", "panel"]);

/** Bars, menus, lines and panels at the two ends stay in sight, and so do the banners above such a bar. */
export function areaOf(screen: ScreenDescription, all: readonly string[], place: "screen" | "area"): Area {
  const typeOf = (id: string) => screen.elements.get(id)?.type;
  const ids = all.filter((id) => !ELSEWHERE.has(typeOf(id) ?? "dialog"));
  const stays = (id: string) => IN_SIGHT.has(typeOf(id) ?? "dialog");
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
  /** The bar in the header of the tab. Without one the tab has no header; one with nothing in it is none. */
  readonly header: string | undefined;
  /** The dialog in front of everything: the last one described, in whatever part. */
  readonly dialog: string | undefined;
  /** The details that lie over the screen, the last one in front. */
  readonly covering: readonly string[];
}

const headerOf = (screen: ScreenDescription, id = "") =>
  elementOf(screen, id, "bar")?.children.length ? id : undefined;

/** In the order they are read, one before those written in it. */
const dialogsIn = (screen: ScreenDescription, ids: readonly string[]): readonly string[] =>
  ids.flatMap((id) => {
    const element = screen.elements.get(id);
    if (element === undefined) return [];
    const inside = dialogsIn(screen, childrenOf(element));
    return element.type === "dialog" ? [id, ...inside] : inside;
  });

export function arranged(screen: ScreenDescription): ArrangedScreen {
  const root = elementOf(screen, "root", "screen");
  const ids = root?.children ?? [];
  return {
    ...areaOf(screen, ids, "screen"),
    header: headerOf(screen, root?.header),
    dialog: dialogsIn(screen, ids).at(-1),
    covering: ids.filter((id) => screen.elements.get(id)?.type === "details"),
  };
}
