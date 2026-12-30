import { cn, type Tone, ToneIcon } from "@fdash-app/ui-kit";
import type { ReactNode } from "react";
import type { PartPlace } from "./screen-blocks.tsx";

/** The frame of a text, which fills its place or has a height of its own among other parts. */
export const textBox = ({ fills = false, isBelowBar = false }: PartPlace) =>
  cn(
    "relative flex min-w-0 flex-col border-border",
    fills ? "min-h-0 flex-1" : "h-(--fd-fill-min-height) rounded-sm border",
    fills && !isBelowBar && "border-t",
  );

/** A line of fdash itself over a text, with what can be done about it. */
export function Note(props: {
  readonly text: string;
  readonly tone?: Tone | undefined;
  readonly children?: ReactNode;
}) {
  const { text, tone, children } = props;
  return (
    <div className="flex min-h-bar flex-wrap items-center gap-2 border-b border-border bg-surface px-3 py-bar-pad text-meta">
      <p role="status" className="m-0 flex min-w-0 items-start gap-1.5">
        <ToneIcon tone={tone} />
        <span className="min-w-0 wrap-anywhere">{text}</span>
      </p>
      {children}
    </div>
  );
}
