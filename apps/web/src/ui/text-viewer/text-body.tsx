import type { TextToolDto } from "@fdash-app/contracts";
import { cn, focusIsFree } from "@fdash-app/ui-kit";
import {
  type KeyboardEvent,
  type Ref,
  useCallback,
  useEffect,
  useId,
  useLayoutEffect,
  useRef,
  useState,
  useSyncExternalStore,
} from "react";
import { useTranslation } from "react-i18next";
import { KEEPS_SIDEWAYS } from "../../features/gestures/keeps-sideways.ts";
import type { Formatters } from "../../features/panel/format.ts";
import type { OpenText } from "../../features/text-viewer/open-texts.ts";
import type { TextSessionOwner } from "../../features/text-viewer/text-session.ts";
import { sayWith } from "./said.ts";
import { TextBar } from "./text-bar.tsx";
import { textChord } from "./text-chord.ts";
import { TextPanel, TextToolbar } from "./text-toolbar.tsx";
import { useTextEvents } from "./use-text-events.ts";

export interface TextBodyProps {
  readonly name: string;
  readonly text: OpenText;
  readonly owner: TextSessionOwner;
  readonly formats: Pick<Formatters, "size" | "count">;
  /** Tab from the text; `undefined` where the app does with it what it does in a list. */
  readonly onTab: (() => void) | undefined;
  /** The text, which takes the focus. */
  readonly ref: Ref<HTMLDivElement>;
}

const COPIES: ReadonlySet<string> = new Set(["Ctrl+C", "Ctrl+Insert"]);
const RUNS_BUTTON: ReadonlySet<string> = new Set(["Enter", "Space", "NumpadEnter"]);

/** An open text: the line over it, its panel, the text itself and the bars. */
export function TextBody({ name, text, owner, formats, onTab, ref }: TextBodyProps) {
  const { t } = useTranslation();
  const say = sayWith(t, formats);
  const { session, drawing } = text;
  const { frame, wordWrap } = useSyncExternalStore(session.subscribe, session.view);
  const across = useSyncExternalStore(drawing.subscribe, drawing.across);
  const [scroller, setScroller] = useState<HTMLDivElement | null>(null);
  const id = useId();
  const { panel, bar } = frame;
  const press = (tool: TextToolDto) => session.tell({ tell: "tool", tool });

  useLayoutEffect(
    () => (scroller === null ? undefined : drawing.attach(scroller, owner)),
    [drawing, scroller, owner],
  );
  useTextEvents(scroller, session, drawing);

  const field = useRef<HTMLInputElement | null>(null);
  const begin = () => {
    field.current?.focus();
    field.current?.select();
  };
  // A panel that opens takes the focus; one that was open when the text came back does not.
  const isHere = useRef(false);
  const opened = useCallback((element: HTMLInputElement | null) => {
    field.current = element;
    if (element === null || !isHere.current) return;
    element.focus();
    element.select();
  }, []);
  useEffect(() => {
    isHere.current = true;
  }, []);
  // What had the focus may be gone with what is drawn now: a panel, Retry after a failure, Stop after a search.
  const focused = useRef<Element | null>(null);
  useLayoutEffect(() => {
    if (focused.current?.isConnected !== false || scroller === null) return;
    focused.current = null;
    if (focusIsFree(scroller)) (field.current ?? scroller).focus({ preventScroll: true });
  });

  const pressed = (event: KeyboardEvent) => {
    if (event.nativeEvent.isComposing) return;
    // Tab goes through the controls; only from the text it goes to the other panel, as from a list.
    if (event.key === "Tab" && event.target !== scroller) event.stopPropagation();
    const chord = textChord(event.nativeEvent);
    if (chord === "Tab" && event.target === scroller && onTab !== undefined) {
      event.preventDefault();
      event.stopPropagation();
      return onTab();
    }
    if (chord === undefined) return;
    // The browser copies the text; the app would copy the files that are marked in a list.
    if (COPIES.has(chord)) event.stopPropagation();
    if (event.target instanceof HTMLButtonElement && RUNS_BUTTON.has(chord)) return;
    const done = session.key(chord, event.target === field.current);
    if (done === "notMine") return;
    event.stopPropagation();
    // The browser scrolls.
    if (done !== "scroll") event.preventDefault();
    if (done === "field") begin();
  };

  return (
    // biome-ignore lint/a11y/useSemanticElements: a fieldset groups the controls of one form; this holds a whole viewer.
    <div
      role="group"
      aria-label={name}
      className="flex min-h-0 min-w-0 flex-1 flex-col"
      onKeyDown={pressed}
      onFocus={(event) => {
        focused.current = event.target;
      }}
      onBlur={() => {
        focused.current = null;
      }}
    >
      <TextToolbar frame={frame} say={say} onTool={press} />
      {panel === null ? null : (
        <TextPanel
          key={panel.panel}
          view={panel}
          say={say}
          field={opened}
          onEdited={(typed) => session.tell({ tell: "edited", text: typed })}
          onTool={press}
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
            wordWrap ? "overflow-x-clip" : "overflow-x-auto",
            bar !== null && "[scrollbar-width:none]",
          )}
          {...{ [KEEPS_SIDEWAYS]: "" }}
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
    </div>
  );
}
