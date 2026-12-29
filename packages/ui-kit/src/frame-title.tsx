import { cn } from "./cn.ts";
import { FOCUS_RING_INSET } from "./focus-ring.ts";
import { type Tone, ToneIcon, toneText } from "./tone-icon.tsx";

/** The heading in the header of a tab, whoever writes it. It is cut where there is no room, and whole when one rests on it. */
export function FrameTitle({ text, tone }: { readonly text: string; readonly tone?: Tone | undefined }) {
  return (
    <h2
      // No stop of its own: the focus comes here where nothing below has it (`focusFrameHeading`, `focusFrameHeader`).
      tabIndex={-1}
      title={text}
      className={cn("m-0 min-w-0 truncate px-2 text-base font-semibold", toneText(tone), FOCUS_RING_INSET)}
    >
      <ToneIcon tone={tone} inText />
      {text}
    </h2>
  );
}
