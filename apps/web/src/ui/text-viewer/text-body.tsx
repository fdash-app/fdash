import type { TextToolDto } from "@fdash-app/contracts";
import { focusIsFree } from "@fdash-app/ui-kit";
import {
  type KeyboardEvent,
  type Ref,
  useCallback,
  useEffect,
  useLayoutEffect,
  useRef,
  useState,
  useSyncExternalStore,
} from "react";
import { useTranslation } from "react-i18next";
import type { Formatters } from "../../features/panel/format.ts";
import type { OpenText } from "../../features/text-viewer/open-texts.ts";
import type { TextSessionOwner } from "../../features/text-viewer/text-session.ts";
import { sayWith } from "./said.ts";
import { textChord } from "./text-chord.ts";
import { TextScroller } from "./text-scroller.tsx";
import { TextPanel, TextToolbar } from "./text-toolbar.tsx";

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
  const { session } = text;
  const { frame } = useSyncExternalStore(session.subscribe, session.view);
  const [scroller, setScroller] = useState<HTMLDivElement | null>(null);
  const { panel } = frame;
  const press = (tool: TextToolDto) => session.tell({ tell: "tool", tool });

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
      <TextScroller
        name={name}
        text={text}
        owner={owner}
        say={say}
        ref={(element) => {
          setScroller(element);
          if (typeof ref === "function") ref(element);
          else if (ref !== null && ref !== undefined) ref.current = element;
        }}
      />
    </div>
  );
}
