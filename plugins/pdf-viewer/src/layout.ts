/**
 * Page sizes and the page in view (pure, so it is tested without a page): the document is shown
 * at the page width (never wider than the first page's own size times `MAX_FIT`) or at a chosen
 * scale, stepped through common zoom levels.
 */

const ZOOM_STEPS = [0.25, 1 / 3, 0.5, 2 / 3, 0.75, 1, 1.25, 1.5, 2, 3, 4] as const;
const MIN_SCALE = ZOOM_STEPS[0];
const MAX_SCALE = ZOOM_STEPS[ZOOM_STEPS.length - 1] ?? 4;
/** A fitted page is drawn at most this much larger than its own size (a small page stays readable). */
const MAX_FIT = 2;

/** At the page width, or a fixed scale (1 is the page's size at 96 dpi as pdf.js defines it). */
export type Zoom = { readonly kind: "width" } | { readonly kind: "scale"; readonly scale: number };

export const FIT_WIDTH: Zoom = { kind: "width" };

/** The scale a zoom draws at, for a page `pageWidth` wide (at scale 1) in a stage `stageWidth` wide. */
export function scaleOf(zoom: Zoom, pageWidth: number, stageWidth: number): number {
  if (zoom.kind === "scale") return zoom.scale;
  if (pageWidth <= 0 || stageWidth <= 0) return 1;
  return Math.max(MIN_SCALE, Math.min(MAX_FIT, stageWidth / pageWidth));
}

/** Where the user is in a document: the page in view (0-based) and the zoom, as the viewer saves it. */
export interface DocumentView {
  readonly page: number;
  readonly zoom: Zoom;
}

/** A saved view, read back with care (an older version may have saved it): else the start, fitted. */
export function savedView(state: unknown): DocumentView {
  const { page, zoom } = (state ?? {}) as { readonly page?: unknown; readonly zoom?: unknown };
  const { kind, scale } = (zoom ?? {}) as { readonly kind?: unknown; readonly scale?: unknown };
  return {
    page: typeof page === "number" && Number.isInteger(page) && page > 0 ? page : 0,
    zoom:
      kind === "scale" && typeof scale === "number" && scale >= MIN_SCALE && scale <= MAX_SCALE
        ? { kind, scale }
        : FIT_WIDTH,
  };
}

/** The next zoom level above (`in`) or below (`out`) the scale shown now. */
export function stepZoom(current: number, direction: "in" | "out"): Zoom {
  const epsilon = 1e-6;
  const next =
    direction === "in"
      ? ZOOM_STEPS.find((step) => step > current + epsilon)
      : [...ZOOM_STEPS].reverse().find((step) => step < current - epsilon);
  return { kind: "scale", scale: next ?? (direction === "in" ? MAX_SCALE : MIN_SCALE) };
}

/**
 * The page in view (0-based): the last one whose top is above the upper third of the stage, so a
 * page counts once it fills most of the view. `tops` are the pages' offsets, in order.
 */
export function pageInView(tops: readonly number[], scrollTop: number, stageHeight: number): number {
  const line = scrollTop + stageHeight / 3;
  let page = 0;
  for (let index = 0; index < tops.length; index += 1) {
    if ((tops[index] ?? 0) <= line) page = index;
    else break;
  }
  return page;
}

/** The scale as people read it: `125 %`. */
export function percent(scale: number): string {
  return `${String(Math.round(scale * 100))} %`;
}

/** Where a page lies in the stage. */
export interface PagePlace {
  readonly top: number;
  readonly height: number;
}

/**
 * How far the stage is scrolled after a page took another place or size, so that the same part of it is at the top. Above the
 * page the distance to it stays.
 */
export function placeAfter(scrollTop: number, before: PagePlace, after: PagePlace): number {
  const into = scrollTop - before.top;
  if (into <= 0 || before.height <= 0) return after.top + into;
  return after.top + (into * after.height) / before.height;
}

/** How far the stage is scrolled to the side after the page took another width: the same part of it stays in the middle. */
export function middleAfter(
  scrollLeft: number,
  stageWidth: number,
  before: { readonly left: number; readonly width: number },
  after: { readonly left: number; readonly width: number },
): number {
  if (before.width <= 0) return scrollLeft;
  const part = (scrollLeft + stageWidth / 2 - before.left) / before.width;
  return Math.max(0, after.left + part * after.width - stageWidth / 2);
}
