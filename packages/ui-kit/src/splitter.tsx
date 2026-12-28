import { type KeyboardEvent, type PointerEvent, useState } from "react";
import { cn } from "./cn.ts";
import { FOCUS_RING } from "./focus-ring.ts";

/** A key the focused splitter understands; the app turns it into a ratio. */
export type SplitterKey = "less" | "more" | "home" | "end" | "reset";

export interface SplitterProps {
  /** `across`: between parts beside each other. `down`: between parts below each other. */
  readonly direction?: "across" | "down";
  readonly className?: string;
  /** Accessible name, e.g. "Panel width". */
  readonly label: string;
  /** The share of the first side in percent (`aria-valuenow`). */
  readonly value: number;
  readonly min: number;
  readonly max: number;
  /** The ratio as read out and shown in the tip while dragging, e.g. "60 : 40". */
  readonly valueText: string;
  /** The pointer is `offset` pixels from the start of the area before the splitter; both areas beside it have `total` (while dragging). */
  readonly onDrag: (offset: number, total: number) => void;
  /** A drag ended: the value now is the one to keep. */
  readonly onDragEnd: () => void;
  readonly onKey: (key: SplitterKey) => void;
  /** Double click: back to where it was at first. */
  readonly onReset: () => void;
}

const ANY_WAY = { Home: "home", End: "end", Enter: "reset" } as const;
const KEYS: Readonly<Record<"across" | "down", Readonly<Record<string, SplitterKey>>>> = {
  across: { ...ANY_WAY, ArrowLeft: "less", ArrowRight: "more" },
  down: { ...ANY_WAY, ArrowUp: "less", ArrowDown: "more" },
};

const LINE_OF = {
  // The grab zone: about 8 px around the visible line, and 24 px for a finger.
  across: "w-px cursor-col-resize before:inset-y-0 before:-inset-x-1 coarse:before:-inset-x-3",
  down: "h-px cursor-row-resize before:inset-x-0 before:-inset-y-1 coarse:before:-inset-y-3",
};

/**
 * A splitter between two areas beside or below each other (owner decision 2026-12-20): a 1 px line with
 * a wider grab zone, the accent colour on hover, focus and while dragging, a tip with the ratio
 * while dragging. Keyboard focusable (`role="separator"`): the arrows of its direction, Home and End, Enter.
 * Props in, events out: the ratio maths is the app's. The areas are the elements before and after it.
 */
export function Splitter(props: SplitterProps) {
  const [dragging, setDragging] = useState(false);
  const { direction = "across" } = props;
  const report = ({ currentTarget, clientX, clientY }: PointerEvent<HTMLDivElement>) => {
    const before = currentTarget.previousElementSibling?.getBoundingClientRect();
    const after = currentTarget.nextElementSibling?.getBoundingClientRect();
    if (before === undefined || after === undefined) return;
    if (direction === "across") props.onDrag(clientX - before.left, after.right - before.left);
    else props.onDrag(clientY - before.top, after.bottom - before.top);
  };
  return (
    // biome-ignore lint/a11y/useSemanticElements: a focusable window splitter (WAI-ARIA) is a separator with a value; <hr> cannot take focus or a value.
    <div
      role="separator"
      tabIndex={0}
      aria-label={props.label}
      aria-orientation={direction === "across" ? "vertical" : "horizontal"}
      aria-valuenow={Math.round(props.value)}
      aria-valuemin={Math.round(props.min)}
      aria-valuemax={Math.round(props.max)}
      aria-valuetext={props.valueText}
      data-dragging={dragging ? "" : undefined}
      className={cn(
        "relative z-10 shrink-0 touch-none bg-border before:absolute before:content-['']",
        LINE_OF[direction],
        FOCUS_RING,
        "hover:bg-accent focus-visible:bg-accent data-dragging:bg-accent",
        props.className,
      )}
      onPointerDown={(event) => {
        if (event.button !== 0) return;
        event.preventDefault();
        event.currentTarget.setPointerCapture?.(event.pointerId);
        setDragging(true);
      }}
      onPointerMove={(event) => {
        if (dragging) report(event);
      }}
      onPointerUp={() => {
        if (!dragging) return;
        setDragging(false);
        props.onDragEnd();
      }}
      onPointerCancel={() => {
        if (!dragging) return;
        setDragging(false);
        props.onDragEnd();
      }}
      onDoubleClick={props.onReset}
      onKeyDown={(event: KeyboardEvent) => {
        const key = KEYS[direction][event.key];
        if (key === undefined) return;
        event.preventDefault();
        // The app keymap must not see these keys as list commands.
        event.stopPropagation();
        props.onKey(key);
      }}
    >
      {dragging ? (
        <span
          aria-hidden="true"
          className="pointer-events-none absolute top-2 left-1/2 -translate-x-1/2 rounded-sm border border-border bg-surface px-1.5 py-0.5 text-meta whitespace-nowrap text-fg shadow-md"
        >
          {props.valueText}
        </span>
      ) : null}
    </div>
  );
}
