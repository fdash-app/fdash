/** Which place in the text is meant by a point beside it. */

export interface Box {
  readonly left: number;
  readonly right: number;
  readonly top: number;
  readonly bottom: number;
}

export interface PlaceBeside {
  /** The piece of text, by its number in reading order. */
  readonly index: number;
  /** Behind it, not before it. */
  readonly isAfter: boolean;
}

/** In the line at that height the end of the nearest piece; between lines the beginning of the one below. */
export function placeBeside(boxes: readonly Box[], x: number, y: number): PlaceBeside | undefined {
  let nearest: (PlaceBeside & { readonly far: number }) | undefined;
  let below: { readonly index: number; readonly top: number } | undefined;
  for (const [index, { left, right, top, bottom }] of boxes.entries()) {
    if (top > y) {
      if (below === undefined || top < below.top) below = { index, top };
      continue;
    }
    if (bottom < y) continue;
    const far = Math.max(left - x, x - right, 0);
    if (nearest === undefined || far < nearest.far) nearest = { index, isAfter: x > right, far };
  }
  if (nearest !== undefined) return { index: nearest.index, isAfter: nearest.isAfter };
  if (below !== undefined) return { index: below.index, isAfter: false };
  return boxes.length === 0 ? undefined : { index: boxes.length - 1, isAfter: true };
}
