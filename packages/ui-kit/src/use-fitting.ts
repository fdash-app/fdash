import { useLayoutEffect, useRef, useState } from "react";
import { flushSync } from "react-dom";

/** Which of these parts fit, by their places; the app decides (web-core `fitting`). One that `stays` always does. */
export type DecideFitting = (
  parts: readonly { readonly width: number; readonly stays: boolean }[],
  room: {
    readonly room: number;
    readonly gap: number;
    /** The width of the dots. */
    readonly more: number;
    /** The dots are there also when all of them fit. */
    readonly hasMore: boolean;
  },
) => ReadonlySet<number>;

interface Fitted {
  /** The places of the items that are seen. */
  readonly shown: ReadonlySet<number>;
  /** How wide it is with everything that may be seen, and with no more than what always is. */
  readonly whole: number | undefined;
  readonly least: number | undefined;
  /** How wide it is with what is seen now. */
  readonly taken: number | undefined;
}

/** Marks a `ControlBar`. */
export const CONTROL_BAR = "data-control-bar";
/** Set for a moment: every menu in the bar takes all the room it could have (`FittedMenu`). */
const MEASURING = "data-measuring";

/**
 * The room a menu could have in its bar. It takes no more than what is seen of it, so its own width does not say that there
 * is room again. All menus of the bar are asked in the same state, so the answer goes by the bar and what else is in it, not
 * by what is seen now: no width has two answers.
 */
function roomOf(menu: HTMLElement): number {
  const bar = barOf(menu);
  bar.setAttribute(MEASURING, "");
  const { width } = menu.getBoundingClientRect();
  bar.removeAttribute(MEASURING);
  return width;
}

/** Without a `ControlBar` around it the menu knows only its own width. */
const barOf = (menu: HTMLElement) => menu.closest<HTMLElement>(`[${CONTROL_BAR}]`) ?? menu;

/**
 * The width of the dots until they were seen: less than they have. A guess that is too wide can stand for good, as dots that are
 * not drawn are not measured, and a menu that fits beside the rest then stays on a line of its own.
 */
const MORE = 0;

/**
 * Measures the items that show (`data-bar-item`) and decides anew when the bar around it, something in that or its items
 * change. An item behind the dots keeps its last width.
 */
export function useFitting(
  line: { readonly current: HTMLDivElement | null },
  items: readonly { readonly id: string; readonly show?: "always" | "never" }[],
  fits: DecideFitting,
): Fitted {
  const widths = useRef(new Map<string, number>());
  const more = useRef(MORE);
  const [fitted, setFitted] = useState<Fitted>(() => ({
    shown: new Set([...items.keys()].filter((at) => items[at]?.show !== "never")),
    whole: undefined,
    least: undefined,
    taken: undefined,
  }));
  const latest = useRef({ items, fits });
  latest.current = { items, fits };
  const decide = () => {
    const box = line.current;
    if (box === null) return;
    const gap = Number.parseFloat(getComputedStyle(box).columnGap) || 0;
    const now = latest.current;
    for (const element of box.querySelectorAll<HTMLElement>("[data-bar-item]")) {
      const item = now.items[Number(element.dataset.barItem)];
      if (item !== undefined) widths.current.set(item.id, element.getBoundingClientRect().width);
    }
    const dots = box.querySelector("[data-bar-more]")?.getBoundingClientRect().width ?? 0;
    if (dots > 0) more.current = dots;
    const places = [...now.items.entries()].filter(([, { show }]) => show !== "never");
    const parts = places.map(([, { id, show }]) => ({
      width: widths.current.get(id) ?? 0,
      stays: show === "always",
    }));
    const hasMore = places.length < now.items.length;
    const staying = parts.filter(({ stays }) => stays);
    const whole = widthOf(parts, gap, hasMore ? more.current : undefined);
    const least = widthOf(staying, gap, staying.length < now.items.length ? more.current : undefined);
    const room = roomOf(box);
    const seen = now.fits(parts, {
      room,
      gap,
      more: more.current,
      hasMore,
    });
    const next: Fitted = {
      shown: new Set(places.flatMap(([at], index) => (seen.has(index) ? [at] : []))),
      whole,
      least: Math.min(whole, least),
      // The room itself where rounding up would be more than there is.
      taken:
        room <= 0
          ? undefined
          : Math.min(
              room,
              widthOf(
                parts.filter((_, index) => seen.has(index)),
                gap,
                seen.size < now.items.length ? more.current : undefined,
              ),
            ),
    };
    setFitted((before) => (isSame(before, next) ? before : next));
  };
  // Without a list of dependencies: what an item shows may have changed its width.
  useLayoutEffect(decide);
  const watch = useRef<((element: Element) => void) | undefined>(undefined);
  // biome-ignore lint/correctness/useExhaustiveDependencies: `line` is a ref, and `decide` reads the latest items.
  useLayoutEffect(() => {
    if (typeof ResizeObserver === "undefined") return undefined;
    // At once, so that no frame shows the actions of the width before.
    const observer = new ResizeObserver(() => flushSync(decide));
    const watched = new WeakSet<Element>();
    watch.current = (element) => {
      if (watched.has(element)) return;
      watched.add(element);
      observer.observe(element);
    };
    return () => observer.disconnect();
  }, []);
  // After every drawing, as something may have come into the bar. The items too: the bar does not change when a font that
  // came late makes a label wider.
  useLayoutEffect(() => {
    if (line.current === null) return;
    const bar = barOf(line.current);
    for (const element of [bar, ...bar.children, ...line.current.children]) watch.current?.(element);
  });
  return fitted;
}

/** Rounded up, so that everything has room in it. */
function widthOf(
  parts: readonly { readonly width: number }[],
  gap: number,
  more: number | undefined,
): number {
  const all = [...parts.map(({ width }) => width), ...(more === undefined ? [] : [more])];
  return Math.ceil(all.reduce((sum, width) => sum + width, 0) + Math.max(0, all.length - 1) * gap);
}

const isSame = (one: Fitted, other: Fitted) =>
  one.whole === other.whole &&
  one.least === other.least &&
  one.taken === other.taken &&
  one.shown.size === other.shown.size &&
  [...one.shown].every((at) => other.shown.has(at));
