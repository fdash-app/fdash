import { type RefObject, useLayoutEffect, useState } from "react";

/** How many pixels the vertical scrollbar of an element takes of its width now: 0 without one, or one that lies over. */
export function useScrollbarWidth(element: RefObject<HTMLElement | null>): number {
  const [width, setWidth] = useState(0);
  // biome-ignore lint/correctness/useExhaustiveDependencies: `element` is a ref.
  useLayoutEffect(() => {
    const box = element.current;
    if (box === null) return undefined;
    const measure = () => setWidth(Math.max(0, box.offsetWidth - box.clientWidth));
    measure();
    if (typeof ResizeObserver === "undefined") return undefined;
    // The content box it watches loses the scrollbar's width when one comes.
    const observer = new ResizeObserver(measure);
    observer.observe(box);
    return () => observer.disconnect();
  }, []);
  return width;
}
