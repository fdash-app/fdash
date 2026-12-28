import { useLayoutEffect, useRef, useState } from "react";

const USUAL_REM = 16;

export interface SharedHeight {
  /** What the boxes have together, in rem; 0 until they are measured. */
  readonly height: number;
  readonly boxOf: (name: string) => (element: HTMLElement | null) => void;
}

/** How much height some boxes below each other share. `names`: which; without any nothing is measured. */
export function useSharedHeight(names: readonly string[]): SharedHeight {
  const boxes = useRef(new Map<string, HTMLElement>());
  const [height, setHeight] = useState(0);
  const all = names.join(" ");
  // biome-ignore lint/correctness/useExhaustiveDependencies: the boxes are there once their names are drawn.
  useLayoutEffect(() => {
    const [first, ...others] = names.flatMap((name) => boxes.current.get(name) ?? []);
    if (first === undefined) return undefined;
    const measure = () => {
      const root = first.ownerDocument.documentElement;
      const rem = Number.parseFloat(getComputedStyle(root).fontSize) || USUAL_REM;
      const px = [first, ...others].reduce((sum, box) => sum + box.getBoundingClientRect().height, 0);
      // A hidden tab has no height, which says nothing.
      if (px > 0) setHeight((before) => (Math.abs(before - px / rem) < 0.01 ? before : px / rem));
    };
    measure();
    if (typeof ResizeObserver === "undefined") return undefined;
    const observer = new ResizeObserver(measure);
    for (const box of [first, ...others]) observer.observe(box);
    return () => observer.disconnect();
  }, [all]);
  return {
    height,
    boxOf: (name) => (element) => {
      if (element === null) boxes.current.delete(name);
      else boxes.current.set(name, element);
    },
  };
}
