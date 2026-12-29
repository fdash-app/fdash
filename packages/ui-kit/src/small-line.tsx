import type { ReactNode } from "react";
import { cn } from "./cn.ts";
import { LINE } from "./line.ts";
import { hasSign, type Tone, ToneIcon, toneText } from "./tone-icon.tsx";

export interface SmallLineItem {
  readonly id: string;
  readonly content: ReactNode;
  /** `text`: it is cut with dots where there is no room. `rest`: nothing but the room that is left. */
  readonly takes?: "text" | "rest";
}

const TAKES = { text: "min-w-0 shrink truncate self-center", rest: "min-w-0 flex-1" };

/**
 * One line of small things, 1 unit high, such as a status with a small button. A button reaches a little over what is above it, as in
 * a status line (`--fd-stacked-line-reach`), and not at all with a finger; to the sides nothing leaves the line.
 */
export function SmallLine({
  items,
  tone,
}: {
  readonly items: readonly SmallLineItem[];
  /** As in a `ControlBar`. */
  readonly tone?: Tone | undefined;
}) {
  return (
    <div
      className={cn(
        LINE,
        "[--fd-line-reach:var(--fd-stacked-line-reach)]",
        "flex min-w-0 items-stretch gap-2 overflow-x-clip bg-statusbar-bg px-2 text-muted-fg in-data-closable:bg-transparent coarse:text-meta",
      )}
    >
      {hasSign(tone) ? (
        <span className="flex shrink-0 self-center">
          <ToneIcon tone={tone} />
        </span>
      ) : null}
      {items.map(({ id, content, takes }) => (
        <div
          key={id}
          className={cn(
            takes === undefined ? "flex min-w-0 shrink-0 items-stretch" : TAKES[takes],
            takes === "text" && toneText(tone),
          )}
        >
          {content}
        </div>
      ))}
    </div>
  );
}
