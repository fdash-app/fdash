import { cn } from "@fdash-app/ui-kit";
import { chordOf } from "@fdash-app/web-core";
import { type KeyboardEvent, type Ref, useEffect, useId, useLayoutEffect, useMemo, useState, useSyncExternalStore } from "react";
import type { OpenText } from "../../features/shared-text/open-texts.ts";
import type { TextLogic } from "../../infrastructure/text-logic/text-logic.ts";
import { TextBar } from "./text-bar.tsx";
import { TextDrawing } from "./text-drawing.ts";
import { TextPanel, TextToolbar } from "./text-toolbar.tsx";
import { useTextEvents } from "./use-text-events.ts";

export interface TextBodyProps {
  readonly name: string;
  readonly text: OpenText;
  readonly wordWrap: boolean;
  /** The text, which takes the focus. */
  readonly ref: Ref<HTMLDivElement>;
}

const COPIES: ReadonlySet<string> = new Set(["Ctrl+C", "Ctrl+Insert"]);
const RUNS_BUTTON: ReadonlySet<string> = new Set(["Enter", "Space", "NumpadEnter"]);

/** An open text: the line over it, its panel, the text itself and the bars. */
export function TextBody({ name, text, wordWrap, ref }: TextBodyProps) {
  const { session, layout } = text;
  const view = useSyncExternalStore(session.subscribe, session.view);
  const [scroller, setScroller] = useState<HTMLDivElement | null>(null);
  const id = useId();
  const act = (tell: (logic: TextLogic) => void) => session.act(tell);

  const drawing = useMemo(
    () => (scroller === null ? undefined : new TextDrawing(scroller, layout)),
    [scroller, layout],
  );
  useLayoutEffect(() => {
    if (drawing === undefined || scroller === null) return undefined;
    scroller.append(layout.root);
    const fitted = (logic: TextLogic) => {
      // Another theme or density comes with another font, and always with another size.
      if (layout.isAnother()) logic.laidAnew();
      logic.sized(...drawing.size());
    };
    const unsubscribe = session.subscribe(() => drawing.draw(session.view()));
    session.resume(fitted);
    const resized = new ResizeObserver(() => session.act(fitted));
    resized.observe(scroller);
    return () => {
      resized.disconnect();
      unsubscribe();
      drawing.end();
    };
  }, [drawing, scroller, session, layout]);
  useTextEvents(scroller, session, drawing);

  const { isFieldUsed } = view;
  const [wasFieldUsed, setWasFieldUsed] = useState(isFieldUsed);
  useEffect(() => {
    if (wasFieldUsed && !isFieldUsed) scroller?.focus({ preventScroll: true });
    setWasFieldUsed(isFieldUsed);
  }, [isFieldUsed, wasFieldUsed, scroller]);

  const pressed = (event: KeyboardEvent) => {
    if (event.nativeEvent.isComposing) return;
    // Tab goes through the controls; only from the text it goes to the other panel, as from a list.
    if (event.key === "Tab" && event.target !== scroller) event.stopPropagation();
    const chord = chordOf(event.nativeEvent)?.replace("Meta", "Ctrl");
    if (chord === undefined) return;
    // The browser copies the text; the app would copy the files that are marked in a list.
    if (COPIES.has(chord)) event.stopPropagation();
    if (event.target instanceof HTMLButtonElement && RUNS_BUTTON.has(chord)) return;
    if (!session.act((logic) => logic.key(chord))) return;
    event.preventDefault();
    event.stopPropagation();
  };

  const isLarge = view.down !== null && view.down.share === null;
  return (
    // biome-ignore lint/a11y/useSemanticElements: a fieldset groups the controls of one form; this holds a whole viewer.
    <div role="group" aria-label={name} className="flex min-h-0 min-w-0 flex-1 flex-col" onKeyDown={pressed}>
      <TextToolbar view={view} onTool={(tool) => act((logic) => logic.tool(tool))} />
      {view.panel === null ? null : (
        <TextPanel
          key={view.panel.label}
          view={view.panel}
          isFieldUsed={isFieldUsed}
          onEdited={(typed) => act((logic) => logic.edited(typed))}
          onTool={(tool) => act((logic) => logic.tool(tool))}
          onFocus={() => isFieldUsed || act((logic) => logic.focused(true))}
        />
      )}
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
          // biome-ignore lint/a11y/noNoninteractiveTabindex: a scrolling region takes the focus so the keyboard scrolls it.
          tabIndex={0}
          className={cn(
            "min-w-0 overflow-y-auto bg-list-bg pt-2 outline-none [overflow-anchor:none]",
            "[&::highlight(found)]:bg-selected-bg [&::highlight(found)]:text-fg",
            "[&::highlight(current)]:bg-accent [&::highlight(current)]:text-accent-fg",
            wordWrap ? "overflow-x-clip" : "overflow-x-auto",
            isLarge && "[scrollbar-width:none]",
          )}
          onFocus={() => isFieldUsed && act((logic) => logic.focused(false))}
        />
        {isLarge && view.down !== null ? (
          <TextBar
            isAcross={false}
            view={view.down}
            controls={id}
            onDrag={(position) => act((logic) => logic.barDragged(false, position))}
            onDrop={() => act((logic) => logic.barDropped(false))}
            onPage={(forward) => act((logic) => logic.barPaged(false, forward))}
          />
        ) : null}
        {isLarge && view.across !== null ? (
          <TextBar
            isAcross
            view={view.across}
            controls={id}
            onDrag={(position) => act((logic) => logic.barDragged(true, position))}
            onDrop={() => act((logic) => logic.barDropped(true))}
            onPage={(forward) => act((logic) => logic.barPaged(true, forward))}
          />
        ) : null}
      </div>
    </div>
  );
}
