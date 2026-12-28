import { useLayoutEffect, useRef, useState } from "react";

/** Which items of these widths fit; the app decides (web-core `fitting`). */
export type DecideFitting = (
  widths: readonly number[],
  room: {
    readonly room: number;
    readonly gap: number;
    readonly menu: number;
    readonly always: ReadonlySet<number>;
  },
) => ReadonlySet<number>;

/** An item of a bar whose others go into a menu; its element has `data-bar-item` with its place. */
export interface FittedItem {
  readonly id: string;
  /** What stands for it in the menu; an item without it always stays in the bar. */
  readonly menu?: unknown;
  /** It takes the room that is left, and gives it back first: only its least width counts. */
  readonly grows?: boolean;
  /** Its text is cut before anything goes into the menu. */
  readonly isCut?: boolean;
  /** It stands in the menu also where there is room. */
  readonly rare?: boolean;
}

const GAP = 8;
const MENU = 44;
/** What stays of a text that is cut, in px. */
const LEAST_TEXT = 64;

/** Measures the items that show and decides anew when the bar or its items change. An item in the menu keeps its last width. */
export function useFitting(
  bar: { readonly current: HTMLDivElement | null },
  items: readonly FittedItem[],
  fits: DecideFitting,
): ReadonlySet<number> {
  const widths = useRef(new Map<string, number>());
  const [shown, setShown] = useState<ReadonlySet<number>>(() => new Set(items.keys()));
  const latest = useRef({ items, fits });
  latest.current = { items, fits };
  const decide = () => {
    const box = bar.current;
    if (box === null) return;
    const now = latest.current;
    for (const element of box.querySelectorAll<HTMLElement>("[data-bar-item]")) {
      const item = now.items[Number(element.dataset.barItem)];
      // One that grows is as wide as the bar lets it, which says nothing: it needs its least width.
      const least = Number.parseFloat(getComputedStyle(element).minWidth) || 0;
      if (item === undefined) continue;
      const own = item.isCut === true ? Math.min(LEAST_TEXT, element.scrollWidth) : element.offsetWidth;
      widths.current.set(item.id, item.grows === true ? least : own);
    }
    const always = new Set([...now.items.keys()].filter((at) => now.items[at]?.menu === undefined));
    const own = now.items.map(({ id, rare }) => (rare === true ? 0 : (widths.current.get(id) ?? 0)));
    // With a rare item the menu is there anyway.
    const hasMenu = now.items.some(({ rare }) => rare === true);
    const place = hasMenu
      ? { room: box.clientWidth - MENU - GAP, menu: 0 }
      : { room: box.clientWidth, menu: MENU };
    const next = now.fits(own, { ...place, gap: GAP, always });
    setShown((before) =>
      before.size === next.size && [...next].every((at) => before.has(at)) ? before : next,
    );
  };
  // Without a list of dependencies: what an item shows may have changed its width.
  useLayoutEffect(decide);
  // biome-ignore lint/correctness/useExhaustiveDependencies: `bar` is a ref, and `decide` reads the latest items.
  useLayoutEffect(() => {
    const box = bar.current;
    if (box === null || typeof ResizeObserver === "undefined") return undefined;
    const observer = new ResizeObserver(() => decide());
    observer.observe(box);
    return () => observer.disconnect();
  }, []);
  return shown;
}
