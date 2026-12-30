/** Marks a part of a text area, which shows its own selection only while it has the focus. */
import { useLayoutEffect, useRef } from "react";
import { cn } from "./cn.ts";
import type { TextEditSelection } from "./text-edit-control.ts";
import { EDIT_ROWS, editWrap, placeOfLetter } from "./text-edit-place.ts";

export interface TextEditMarkProps {
  readonly area: HTMLTextAreaElement;
  /** The part. Whoever changes the text gives another one, or none. */
  readonly part: TextEditSelection;
  readonly wrap: boolean;
}

/**
 * A copy of only the lines with the part lies over the area, with the same rows. All of it is transparent but the part. Being over
 * the area, not under it, it needs nothing of the area, and it takes nothing that is meant for it.
 */
export function TextEditMark({ area, part, wrap }: TextEditMarkProps) {
  const { from, to } = part;
  const view = useRef<HTMLDivElement>(null);
  const copy = useRef<HTMLDivElement>(null);
  const mark = useRef<HTMLSpanElement>(null);

  // biome-ignore lint/correctness/useExhaustiveDependencies: another part or wrap has other rows.
  useLayoutEffect(() => {
    const [box, lines, marked] = [view.current, copy.current, mark.current];
    if (box === null || lines === null || marked === null) return undefined;
    let top = 0;
    let measured = "";
    const follow = () => {
      box.style.setProperty("--x", `${-area.scrollLeft}px`);
      box.style.setProperty("--y", `${top - area.scrollTop}px`);
    };
    const place = () => {
      box.style.setProperty("--width", `${area.clientWidth}px`);
      box.style.setProperty("--height", `${area.clientHeight}px`);
      // Finding the place takes a look at the whole text: only when the rows are others.
      const rows = `${area.clientWidth} ${lines.offsetHeight}`;
      if (rows !== measured) {
        measured = rows;
        const own = (marked.getClientRects()[0]?.top ?? 0) - lines.getBoundingClientRect().top;
        top = placeOfLetter(area, from).top - own;
      }
      follow();
    };
    place();
    area.addEventListener("scroll", follow, { passive: true });
    // The font may be another one while the area has the same size.
    const sizes = typeof ResizeObserver === "undefined" ? undefined : new ResizeObserver(place);
    sizes?.observe(area);
    sizes?.observe(lines);
    return () => {
      area.removeEventListener("scroll", follow);
      sizes?.disconnect();
    };
  }, [area, part, wrap]);

  const text = area.value;
  const lineEnd = text.indexOf("\n", to);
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
          "absolute top-(--y) left-(--x) box-border text-transparent",
          wrap ? "w-(--width)" : "w-max",
          EDIT_ROWS,
          editWrap(wrap),
        )}
      >
        {text.slice(text.lastIndexOf("\n", from - 1) + 1, from)}
        <span ref={mark} data-testid="text-edit-mark" className="bg-accent text-accent-fg">
          {text.slice(from, to)}
        </span>
        {text.slice(to, lineEnd === -1 ? text.length : lineEnd)}
      </div>
    </div>
  );
}
