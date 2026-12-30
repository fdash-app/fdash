import { type RefObject, useLayoutEffect, useReducer, useRef, useState } from "react";

/** The width of an element in rem, `undefined` before it was measured. What it means is decided by web-core. */
export function useWidthInRem(element: RefObject<HTMLElement | null>): number | undefined {
  const [width, setWidth] = useState<number | undefined>(undefined);
  // biome-ignore lint/correctness/useExhaustiveDependencies: `element` is a ref.
  useLayoutEffect(() => observeWidth(element.current, setWidth), []);
  return width;
}

/**
 * What an element's width means, as `of` says it. Unlike {@link useWidthInRem} it draws again only when that changes
 * (`isSame`), not with every pixel. The first measure is taken before the element is painted. A hidden element, which has
 * no width, keeps what it had.
 */
export function useByWidth<T>(
  element: RefObject<HTMLElement | null>,
  of: (widthInRem: number | undefined) => T,
  isSame: (one: T, other: T) => boolean,
): T {
  const width = useRef<number | undefined>(undefined);
  const [, redraw] = useReducer((times: number) => times + 1, 0);
  const answer = of(width.current);
  const latest = useRef({ of, isSame, answer });
  useLayoutEffect(() => {
    latest.current = { of, isSame, answer };
  });
  // biome-ignore lint/correctness/useExhaustiveDependencies: `element` is a ref.
  useLayoutEffect(
    () =>
      observeWidth(element.current, (measured) => {
        if (measured === 0) return;
        width.current = measured;
        const { of, isSame, answer } = latest.current;
        if (!isSame(of(measured), answer)) redraw();
      }),
    [],
  );
  return answer;
}

/** Tells the width of `box` in rem now and whenever it changes; returns how to stop. */
function observeWidth(box: HTMLElement | null, tell: (widthInRem: number) => void): (() => void) | undefined {
  if (box === null) return undefined;
  const rem = Number.parseFloat(getComputedStyle(box.ownerDocument.documentElement).fontSize) || 16;
  const measure = () => tell(box.clientWidth / rem);
  measure();
  if (typeof ResizeObserver === "undefined") return undefined;
  const observer = new ResizeObserver(measure);
  observer.observe(box);
  return () => observer.disconnect();
}
