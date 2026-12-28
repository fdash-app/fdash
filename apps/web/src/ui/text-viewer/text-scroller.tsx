import { cn, SELECTION_REGION } from "@fdash-app/ui-kit";
import { type Ref, useId, useLayoutEffect, useState, useSyncExternalStore } from "react";
import { KEEPS_SIDEWAYS } from "../../features/gestures/keeps-sideways.ts";
import type { OpenText } from "../../features/text-viewer/open-texts.ts";
import type { TextSessionOwner } from "../../features/text-viewer/text-session.ts";
import type { Say } from "./said.ts";
import { TextBar } from "./text-bar.tsx";
import { isAwaited } from "./text-waiting.tsx";
import { useTextEvents } from "./use-text-events.ts";

export interface TextScrollerProps {
  readonly name: string;
  readonly text: OpenText;
  readonly owner: TextSessionOwner;
  readonly say: Say;
  /** The text, which takes the focus. */
  readonly ref: Ref<HTMLDivElement>;
}

/** The lines of an open text, which scroll, with the bars of one that is not loaded whole. */
export function TextScroller({ name, text, owner, say, ref }: TextScrollerProps) {
  const { session, drawing } = text;
  const view = useSyncExternalStore(session.subscribe, session.view);
  const {
    frame: { bar },
    wordWrap,
  } = view;
  const across = useSyncExternalStore(drawing.subscribe, drawing.across);
  const [scroller, setScroller] = useState<HTMLDivElement | null>(null);
  const id = useId();
  useLayoutEffect(
    () => (scroller === null ? undefined : drawing.attach(scroller, owner)),
    [drawing, scroller, owner],
  );
  useTextEvents(scroller, session, drawing);
  return (
    <div className="grid min-h-0 flex-1 grid-cols-[minmax(0,1fr)_auto] grid-rows-[minmax(0,1fr)_auto]">
      <div
        ref={(element) => {
          setScroller(element);
          if (typeof ref === "function") ref(element);
          else if (ref !== null && ref !== undefined) ref.current = element;
        }}
        id={id}
        role="document"
        aria-label={name}
        aria-busy={isAwaited(view)}
        // biome-ignore lint/a11y/noNoninteractiveTabindex: a scrolling region takes the focus so the keyboard scrolls it.
        tabIndex={0}
        className={cn(
          "min-w-0 overflow-y-auto bg-list-bg outline-none [overflow-anchor:none]",
          "[&::highlight(found)]:bg-selected-bg [&::highlight(found)]:text-fg",
          "[&::highlight(current)]:bg-accent [&::highlight(current)]:text-accent-fg",
          wordWrap ? "overflow-x-clip" : "overflow-x-auto",
          bar !== null && "[scrollbar-width:none]",
        )}
        {...{ [KEEPS_SIDEWAYS]: "" }}
        {...SELECTION_REGION}
      />
      {bar === null ? null : (
        <TextBar
          isAcross={false}
          position={bar.position}
          label={bar.label === null ? undefined : say(bar.label)}
          controls={id}
          onDrag={(position) => session.tell({ tell: "bar", position })}
          onDrop={() => session.tell({ tell: "bar", position: null })}
          onPage={(isForward) => drawing.page(false, isForward)}
        />
      )}
      {bar === null || across === null ? null : (
        <TextBar
          isAcross
          position={across}
          controls={id}
          onDrag={(position) => drawing.scrollAcross(position)}
          onDrop={() => undefined}
          onPage={(isForward) => drawing.page(true, isForward)}
        />
      )}
    </div>
  );
}
