/** Marks what a search found in a text area, which shows no more than its own selection, and that only while it has the focus. */
import { type ReactNode, useCallback, useLayoutEffect, useRef, useState } from "react";
import { cn } from "./cn.ts";
import type { TextEditSelection } from "./text-edit-control.ts";
import { EDIT_ROWS, editWrap } from "./text-edit-place.ts";
import { type TextInSight, textInSight } from "./text-edit-sight.ts";

export interface TextEditFound {
  /** All places, from the first on; they do not overlap. */
  readonly places: readonly TextEditSelection[];
  /** The one of them that is selected. */
  readonly current?: TextEditSelection | undefined;
}

export interface TextEditMarksProps {
  readonly area: HTMLTextAreaElement;
  /** Whoever changes the text gives other ones, or none. */
  readonly found: TextEditFound;
  readonly wrap: boolean;
}

/**
 * A copy of only the lines in sight, and of some beyond, lies over the area, with the same rows. All of it is transparent but what was
 * found. Being over the area, not under it, it needs nothing of the area, and it takes nothing that is meant for it.
 */
export function TextEditMarks({ area, found, wrap }: TextEditMarksProps) {
  const [part, setPart] = useState<TextInSight>();
  const view = useRef<HTMLDivElement>(null);
  const copy = useRef<HTMLDivElement>(null);

  const shown = useRef(part);
  shown.current = part;
  const lay = useCallback(() => {
    const [box, lines, part] = [view.current, copy.current, shown.current];
    if (box !== null && lines !== null && part !== undefined) layOver(area, box, lines, part);
  }, [area]);

  // biome-ignore lint/correctness/useExhaustiveDependencies: with another wrap the rows are others.
  useLayoutEffect(() => {
    const look = () => {
      const next = textInSight(area);
      setPart((before) => (isSame(before, next) ? before : next));
      lay();
    };
    const scrolled = () => {
      if (view.current !== null) follow(area, view.current);
      const part = shown.current;
      if (part?.isGuess === true) return;
      if (part?.pieces !== undefined || !covers(view.current, copy.current, part, area)) look();
    };
    look();
    area.addEventListener("scroll", scrolled, { passive: true });
    const sizes = typeof ResizeObserver === "undefined" ? undefined : new ResizeObserver(look);
    sizes?.observe(area);
    // The font may be another one while the area has the same size.
    if (copy.current !== null) sizes?.observe(copy.current);
    return () => {
      area.removeEventListener("scroll", scrolled);
      sizes?.disconnect();
    };
  }, [area, found, wrap, lay]);
  // The copy is another one after each drawing, before anybody sees it.
  useLayoutEffect(lay);

  return (
    <div
      ref={view}
      aria-hidden="true"
      translate="no"
      className="pointer-events-none absolute top-0 left-0 h-(--height) w-(--width) overflow-clip select-none"
    >
      <div
        ref={copy}
        className={cn(
          "absolute top-[calc(var(--top)-var(--y))] left-(--x) box-border text-transparent",
          wrap ? "w-(--width)" : "w-max",
          EDIT_ROWS,
          editWrap(wrap),
        )}
      >
        {part !== undefined && marked(area.value, part, found)}
      </div>
    </div>
  );
}

function isSame(one: TextInSight | undefined, other: TextInSight | undefined): boolean {
  if (one === undefined || other === undefined) return one === other;
  if (one.pieces !== undefined || other.pieces !== undefined) return false;
  return (
    one.from === other.from && one.to === other.to && one.letter === other.letter && one.top === other.top
  );
}

/** Puts the copy where its lines are in the area. */
function layOver(area: HTMLTextAreaElement, box: HTMLElement, lines: HTMLElement, part: TextInSight): void {
  box.style.setProperty("--width", `${area.clientWidth}px`);
  box.style.setProperty("--height", `${area.clientHeight}px`);
  const own = topOfLetter(lines, part.letter - part.from) - lines.getBoundingClientRect().top;
  box.style.setProperty("--top", `${part.top - own}px`);
  follow(area, box);
}

function follow(area: HTMLTextAreaElement, box: HTMLElement): void {
  box.style.setProperty("--x", `${-area.scrollLeft}px`);
  box.style.setProperty("--y", `${area.scrollTop}px`);
}

/** Whether all that is in sight is in the copy. */
function covers(
  box: HTMLElement | null,
  lines: HTMLElement | null,
  part: TextInSight | undefined,
  area: HTMLTextAreaElement,
): boolean {
  if (box === null || lines === null || part === undefined) return false;
  const [seen, own] = [box.getBoundingClientRect(), lines.getBoundingClientRect()];
  const isBelow = part.from > 0 && own.top > seen.top;
  return !isBelow && (part.to === area.textLength || own.bottom >= seen.bottom);
}

/** Where the row of a letter of an element begins on the screen. */
function topOfLetter(element: HTMLElement, letter: number): number {
  const texts = element.ownerDocument.createTreeWalker(element, NodeFilter.SHOW_TEXT);
  let before = 0;
  while (texts.nextNode()) {
    const { currentNode: node } = texts;
    const length = node.nodeValue?.length ?? 0;
    if (letter < before + length) {
      const range = element.ownerDocument.createRange();
      range.setStart(node, letter - before);
      range.setEnd(node, letter - before + 1);
      const [box] = range.getClientRects();
      if (box !== undefined) return box.top;
      break;
    }
    before += length;
  }
  return element.getBoundingClientRect().top;
}

/** In the colours of the text viewer. */
function Mark({ text, isCurrent }: { readonly text: string; readonly isCurrent: boolean }) {
  return isCurrent ? (
    <span data-testid="text-edit-mark" className="bg-accent text-accent-fg">
      {text}
    </span>
  ) : (
    <span data-testid="text-edit-match" className="bg-selected-bg text-fg">
      {text}
    </span>
  );
}

/** The letters of a part, with all that was found in it marked. */
function marked(text: string, part: TextInSight, { places, current }: TextEditFound): readonly ReactNode[] {
  const drawn: ReactNode[] = [];
  let at = part.from;
  for (const piece of part.pieces ?? [part]) {
    for (let next = firstAfter(places, Math.max(piece.from, at)); next < places.length; next++) {
      const place = places[next];
      if (place === undefined || place.from >= piece.to) break;
      const from = Math.max(place.from, at);
      const to = Math.min(place.to, part.to);
      drawn.push(
        text.slice(at, from),
        <Mark key={place.from} text={text.slice(from, to)} isCurrent={place.from === current?.from} />,
      );
      at = to;
    }
  }
  drawn.push(text.slice(at, part.to));
  return drawn;
}

/** The first place that ends after a letter. */
function firstAfter(places: readonly TextEditSelection[], letter: number): number {
  let [low, high] = [0, places.length];
  while (low < high) {
    const middle = (low + high) >> 1;
    if ((places[middle]?.to ?? 0) > letter) high = middle;
    else low = middle + 1;
  }
  return low;
}
