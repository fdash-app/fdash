import { cn } from "@fdash-app/ui-kit";
import { chordOf } from "@fdash-app/web-core";
import {
  type KeyboardEvent,
  type Ref,
  useEffect,
  useId,
  useLayoutEffect,
  useState,
  useSyncExternalStore,
} from "react";
import type { OpenText } from "../../features/shared-text/open-texts.ts";
import type { TextLogic } from "../../infrastructure/text-logic/text-logic.ts";
import { TextBar } from "./text-bar.tsx";
import { TextPanel, TextToolbar } from "./text-toolbar.tsx";
import { useTextEvents } from "./use-text-events.ts";

export interface TextBodyProps {
  readonly name: string;
  readonly text: OpenText;
  /** The text, which takes the focus. */
  readonly ref: Ref<HTMLDivElement>;
}

const COPIES: ReadonlySet<string> = new Set(["Ctrl+C", "Ctrl+Insert"]);
const RUNS_BUTTON: ReadonlySet<string> = new Set(["Enter", "Space", "NumpadEnter"]);

/** An open text: the line over it, its panel, the text itself and the bars. */
export function TextBody({ name, text, ref }: TextBodyProps) {
  const { session, drawing } = text;
  const view = useSyncExternalStore(session.subscribe, session.view);
  const across = useSyncExternalStore(drawing.subscribe, drawing.across);
  const [scroller, setScroller] = useState<HTMLDivElement | null>(null);
  const id = useId();
  const act = (tell: (logic: TextLogic) => void) => session.act(tell);

  useLayoutEffect(() => (scroller === null ? undefined : drawing.attach(scroller)), [drawing, scroller]);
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
    const done = session.act((logic) => logic.key(chord));
    if (done === "notMine") return;
    event.stopPropagation();
    if (done === "done") event.preventDefault();
  };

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
            "min-w-0 overflow-y-auto bg-list-bg outline-none [overflow-anchor:none]",
            "[&::highlight(found)]:bg-selected-bg [&::highlight(found)]:text-fg",
            "[&::highlight(current)]:bg-accent [&::highlight(current)]:text-accent-fg",
            view.wordWrap ? "overflow-x-clip" : "overflow-x-auto",
            view.bar !== null && "[scrollbar-width:none]",
          )}
          onFocus={() => isFieldUsed && act((logic) => logic.focused(false))}
        />
        {view.bar === null ? null : (
          <TextBar
            isAcross={false}
            view={view.bar}
            controls={id}
            onDrag={(position) => act((logic) => logic.barHeld(position))}
            onDrop={() => act((logic) => logic.barHeld(null))}
            onPage={(isForward) => drawing.page(false, isForward)}
          />
        )}
        {view.bar === null || across === null ? null : (
          <TextBar
            isAcross
            view={{ position: across, label: null }}
            controls={id}
            onDrag={(position) => drawing.scrollAcross(position)}
            onDrop={() => undefined}
            onPage={(isForward) => drawing.page(true, isForward)}
          />
        )}
      </div>
    </div>
  );
}
