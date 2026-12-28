import type { ReactNode } from "react";
import { cn } from "./cn.ts";
import { NO_DRAG_REGION } from "./window-region.ts";

export interface ControlBarItem {
  readonly id: string;
  readonly content: ReactNode;
  /**
   * `field`: as wide as there is room, between its least and its most width. `choice`: a drop-down list, as wide as it is. Both are hit over the
   * whole height of the bar. `text`: it is cut with dots before anything else gives way. `menu`: a `FittedMenu`. `rest`: nothing but the
   * room that is left. Without it, as wide as it is.
   */
  readonly takes?: "field" | "choice" | "text" | "menu" | "rest";
  /** About how many letters of a `text` stay at least. */
  readonly letters?: number;
}

export interface ControlBarProps {
  /** Its accessible name; in the header it needs none. */
  readonly label?: string;
  readonly items: readonly ControlBarItem[];
  /** `header`: in the header of a tab, always in one line and no higher than what is in it. */
  readonly place?: "bar" | "header";
}

const PLACES = {
  // A second line is as far from the first one as in a bar of its own.
  bar: "flex min-h-bar min-w-0 flex-wrap items-center gap-x-2 gap-y-[calc(2*var(--fd-bar-pad-y))] py-bar-pad",
  // A field is as high as a button there, though a line of its text wants more. A native drop-down list cuts the letters that go below the line
  // at that height, whatever its line height is, so with a mouse it is the kind that centres them, or has
  // smaller letters where the browser does not know that kind.
  header: cn(
    "flex min-w-0 flex-1 items-center gap-2 [--menu-wrap:nowrap]",
    "[&_:is(input,select)]:h-control [&_:is(input,select)]:leading-(--fd-tool-text-height) fine:[&_select]:[appearance:base-select] fine:not-supports-[appearance:base-select]:[&_select]:text-sm",
  ),
};

const FULL_HEIGHT = "-my-bar-pad block py-bar-pad";
/** Who gets the free room first grows most: a menu, then fields, then texts; a spacer has what nobody else needs. */
const TAKES = {
  choice: cn(FULL_HEIGHT, "max-w-full min-w-0 shrink-0"),
  field: cn(
    FULL_HEIGHT,
    "max-w-(--fd-bar-field-most) min-w-0 shrink grow-1000000 basis-(--fd-bar-field-least)",
  ),
  text: "max-w-max min-w-(--least) shrink-0 grow-1000 basis-0 truncate",
  menu: "contents",
  rest: "min-w-0 flex-1",
};
/** What stays of a longer text. */
const LETTERS = 8;

/**
 * One line of things beside each other, as high as a bar of fdash. It only arranges them: when even their least widths do not fit, it takes a
 * second line.
 */
export function ControlBar({ label, items, place = "bar" }: ControlBarProps) {
  return (
    <div {...(label === undefined ? {} : { role: "group", "aria-label": label })} className={PLACES[place]}>
      {items.map(({ id, content, takes, letters = 0 }, at) => {
        // A tap above or below a field is one on it, as its label is.
        const Holder = takes === "field" || takes === "choice" ? "label" : "span";
        return (
          <Holder
            key={id}
            className={cn(
              // Not the texts and the free room: the header of a window drags it.
              takes !== "text" && takes !== "rest" && NO_DRAG_REGION,
              takes === undefined ? "flex max-w-full min-w-0 shrink-0" : TAKES[takes],
              // At the end of a bar its dots are at the end too, however little is seen.
              takes === "menu" && at > 0 && at === items.length - 1 && "[--menu-justify:flex-end]",
            )}
            style={{ "--least": takes === "text" ? `${Math.min(LETTERS, letters)}ch` : undefined }}
          >
            {content}
          </Holder>
        );
      })}
    </div>
  );
}
