import { type RefObject, useLayoutEffect, useState } from "react";
import { UNIT_PX } from "./density.ts";

const USUAL_REM = 16;

/** The unit of fdash's frame in rem, measured at an element that is 1 unit high. It changes with the size of text and the density. */
export function useUnitInRem(element: RefObject<HTMLElement | null>): number {
  const [unit, setUnit] = useState(UNIT_PX.fine / USUAL_REM);
  // biome-ignore lint/correctness/useExhaustiveDependencies: `element` is a ref.
  useLayoutEffect(() => {
    const box = element.current;
    if (box === null) return undefined;
    const measure = () => {
      const rem =
        Number.parseFloat(getComputedStyle(box.ownerDocument.documentElement).fontSize) || USUAL_REM;
      if (box.offsetHeight > 0) setUnit(box.offsetHeight / rem);
    };
    measure();
    if (typeof ResizeObserver === "undefined") return undefined;
    const observer = new ResizeObserver(measure);
    observer.observe(box);
    return () => observer.disconnect();
  }, []);
  return unit;
}
