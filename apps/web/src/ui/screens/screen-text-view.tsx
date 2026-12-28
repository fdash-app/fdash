import type { ScreenElementOf, TextFrameDto, TextSaidKeyDto } from "@fdash-app/contracts";
import { Button, cn } from "@fdash-app/ui-kit";
import { type KeyboardEvent, useCallback, useEffect, useRef, useSyncExternalStore } from "react";
import { useTranslation } from "react-i18next";
import { useScreenText } from "../../features/screens/use-screen-text.ts";
import type { OpenText } from "../../features/text-viewer/open-texts.ts";
import { useViewersView } from "../../features/viewers/viewers-context.ts";
import { loadPart } from "../text-viewer/load-text-part.ts";
import { type Say, sayWith } from "../text-viewer/said.ts";
import { textChord } from "../text-viewer/text-chord.ts";
import { type Drawn, useDrawing } from "./drawing.ts";
import type { PartPlace } from "./screen-blocks.tsx";
import { useAskedFocus } from "./use-asked-focus.ts";

const COPIES: ReadonlySet<string> = new Set(["Ctrl+C", "Ctrl+Insert"]);
/** Pressed before the text is there they are done once it is. */
const KEPT: ReadonlySet<string> = new Set(["Home", "End", "Ctrl+Home", "Ctrl+End"]);
/** What the plugin is told of the text, and says itself where it wants to. */
const FOR_PLUGIN: ReadonlySet<TextSaidKeyDto> = new Set(["binary", "windows1252", "broken"]);

/** A text of any size, which fdash reads, draws, searches and follows itself; the plugin says how, and hears how it is. */
export function ScreenTextView({
  element,
  fills = false,
  isBelowBar = false,
}: Drawn<ScreenElementOf<"textView">> & PartPlace) {
  const { t } = useTranslation();
  const { tabId, pluginId, session, typing, texts } = useDrawing();
  const { formats } = useViewersView();
  const say = sayWith(t, formats);
  const { opened, failure } = useScreenText({
    load: loadPart,
    element,
    tabId,
    pluginId,
    drawn: typing(),
    plugin: session(),
    say,
    strings: { closed: t("textViewer.closed"), broke: (why) => t("textViewer.broke", { why }) },
  });
  const text = opened?.text;
  const TextScroller = opened?.code.TextScroller;
  const shown = useRef<HTMLDivElement>(null);
  const early = useRef<string>(undefined);
  const hadFocus = useRef(false);
  useAskedFocus(element.id, shown);

  const { view } = element;
  const drawn = text?.session;
  useEffect(() => (drawn === undefined ? undefined : texts.show(view, drawn)), [texts, view, drawn]);

  // What stands for the text had the focus until it came.
  const place = useCallback((next: HTMLDivElement | null) => {
    const before = shown.current;
    if (next === null && before !== null) hadFocus.current = before.ownerDocument.activeElement === before;
    shown.current = next;
    if (next === null || !hadFocus.current) return;
    hadFocus.current = false;
    next.focus({ preventScroll: true });
  }, []);
  useEffect(() => {
    if (early.current === undefined || text === undefined) return;
    text.session.key(early.current, false);
    early.current = undefined;
  }, [text]);

  const pressed = (event: KeyboardEvent) => {
    const chord = event.nativeEvent.isComposing ? undefined : textChord(event.nativeEvent);
    if (chord === undefined || event.target !== shown.current) return;
    if (text === undefined) {
      if (KEPT.has(chord)) early.current = chord;
      return;
    }
    // The browser copies the text; the app would copy the files that are marked in a list.
    if (COPIES.has(chord)) event.stopPropagation();
    const done = text.session.key(chord, false);
    if (done === "notMine") return;
    event.stopPropagation();
    // The browser scrolls.
    if (done !== "scroll") event.preventDefault();
  };

  return (
    // biome-ignore lint/a11y/noStaticElementInteractions: it only hears the keys of the text in it.
    <div
      className={cn(
        "flex min-w-0 flex-col border-border",
        fills ? "min-h-0 flex-1" : "h-(--fd-fill-min-height) rounded-sm border",
        fills && !isBelowBar && "border-t",
      )}
      onKeyDown={pressed}
    >
      {failure !== undefined ? (
        <Note text={failure.why} onRetry={failure.retry} />
      ) : opened === undefined || text === undefined || TextScroller === undefined ? (
        <div
          ref={place}
          role="document"
          aria-label={element.label}
          aria-busy="true"
          // biome-ignore lint/a11y/noNoninteractiveTabindex: it holds the focus for the text that comes.
          tabIndex={0}
          className="min-h-0 flex-1 outline-none"
        />
      ) : (
        <>
          <NoteOf text={text} say={say} onRetried={() => shown.current?.focus({ preventScroll: true })} />
          <TextScroller
            key={text.key}
            name={element.label}
            text={text}
            owner={opened.owner}
            say={say}
            ref={place}
          />
        </>
      )}
    </div>
  );
}

const noteIn = ({ note }: TextFrameDto) => (note === null || FOR_PLUGIN.has(note.said.key) ? null : note);

/** What fdash itself has to say of the text: why it is not read any more, or not copied. */
function NoteOf(props: {
  readonly text: OpenText;
  readonly say: Say;
  /** The button goes with what it repeats, and the focus was on it. */
  readonly onRetried: () => void;
}) {
  const { session } = props.text;
  const note = noteIn(useSyncExternalStore(session.subscribe, session.view).frame);
  if (note === null) return null;
  const retry = () => {
    props.onRetried();
    session.tell({ tell: "tool", tool: "retry" });
  };
  return <Note text={props.say(note.said)} onRetry={note.isFailure ? retry : undefined} />;
}

function Note({ text, onRetry }: { readonly text: string; readonly onRetry: (() => void) | undefined }) {
  const { t } = useTranslation();
  return (
    <div className="flex min-h-bar flex-wrap items-center gap-2 border-b border-border bg-surface px-3 py-bar-pad text-meta">
      <p role="status" className="m-0 min-w-0">
        {text}
      </p>
      {onRetry === undefined ? null : <Button onClick={onRetry}>{t("textViewer.tools.retry.label")}</Button>}
    </div>
  );
}
