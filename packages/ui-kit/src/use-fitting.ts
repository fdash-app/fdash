import { useLayoutEffect, useRef, useState } from "react";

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
}

/** The width of the dots until they were seen. */
const MORE = 44;

/**
 * Measures the items that show (`data-bar-item`) and decides anew when the line or its items change. An item behind the dots keeps its last
 * width.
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
    const seen = now.fits(parts, {
      room: box.getBoundingClientRect().width,
      gap,
      more: more.current,
      hasMore,
    });
    const next: Fitted = {
      shown: new Set(places.flatMap(([at], index) => (seen.has(index) ? [at] : []))),
      whole,
      least: Math.min(whole, least),
    };
    setFitted((before) => (isSame(before, next) ? before : next));
  };
  // Without a list of dependencies: what an item shows may have changed its width.
  useLayoutEffect(decide);
  // biome-ignore lint/correctness/useExhaustiveDependencies: `line` is a ref, and `decide` reads the latest items.
  useLayoutEffect(() => {
    const box = line.current;
    if (box === null || typeof ResizeObserver === "undefined") return undefined;
    const observer = new ResizeObserver(() => decide());
    observer.observe(box);
    return () => observer.disconnect();
  }, []);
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
  one.shown.size === other.shown.size &&
  [...one.shown].every((at) => other.shown.has(at));
