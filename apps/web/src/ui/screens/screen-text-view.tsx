import type { ScreenElementOf, TextEncodingDto, TextEncodingViewDto } from "@fdash-app/contracts";
import { Button, cn, Select } from "@fdash-app/ui-kit";
import {
  type KeyboardEvent,
  type ReactNode,
  useCallback,
  useEffect,
  useRef,
  useSyncExternalStore,
} from "react";
import { useTranslation } from "react-i18next";
import { useScreenText } from "../../features/screens/use-screen-text.ts";
import type { OpenText } from "../../features/text-viewer/open-texts.ts";
import { useViewersView } from "../../features/viewers/viewers-context.ts";
import { loadPart } from "../text-viewer/load-text-part.ts";
import { type Say, sayWith } from "../text-viewer/said.ts";
import { textChord } from "../text-viewer/text-chord.ts";
import { TextWaiting } from "../text-viewer/text-waiting.tsx";
import { type Drawn, useDrawing } from "./drawing.ts";
import type { PartPlace } from "./screen-blocks.tsx";
import { handToText } from "./text-keys.ts";
import { useAskedFocus } from "./use-asked-focus.ts";

/** Pressed before the text is there they are done once it is. */
const KEPT: ReadonlySet<string> = new Set(["Home", "End", "Ctrl+Home", "Ctrl+End"]);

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
  useEffect(
    () => (text === undefined ? undefined : texts.show(view, text, fills)),
    [texts, view, text, fills],
  );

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
    text.session.key(early.current);
    early.current = undefined;
  }, [text]);

  const pressed = (event: KeyboardEvent) => {
    const chord = event.nativeEvent.isComposing ? undefined : textChord(event.nativeEvent);
    if (chord === undefined || event.target !== shown.current) return;
    if (text === undefined) {
      if (KEPT.has(chord)) early.current = chord;
      return;
    }
    handToText(text, event);
  };

  return (
    // biome-ignore lint/a11y/noStaticElementInteractions: it only hears the keys of the text in it.
    <div
      className={cn(
        "relative flex min-w-0 flex-col border-border",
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
          <NoteOf
            hasOwnChoice={element.encoding !== undefined}
            text={text}
            say={say}
            onRetried={() => shown.current?.focus({ preventScroll: true })}
            onEncoding={opened.choose}
          />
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
      {failure === undefined ? <TextWaiting session={text?.session} /> : null}
    </div>
  );
}

/**
 * What fdash itself has to say of the text: why it is not read any more, or how it is read, with the choice of another encoding. A plugin
 * that offers the choice says itself that the encoding was guessed.
 */
function NoteOf(props: {
  readonly hasOwnChoice: boolean;
  readonly text: OpenText;
  readonly say: Say;
  /** The button goes with what it repeats, and the focus was on it. */
  readonly onRetried: () => void;
  readonly onEncoding: (encoding: TextEncodingDto | null) => void;
}) {
  const { session } = props.text;
  const { frame } = useSyncExternalStore(session.subscribe, session.view);
  const encoding = props.hasOwnChoice ? null : frame.encoding;
  const note = props.hasOwnChoice && frame.note?.said.key === "notUtf8" ? null : frame.note;
  if (note === null && encoding === null) return null;
  const retry = () => {
    props.onRetried();
    session.tell({ tell: "retry" });
  };
  return (
    <Note
      text={note === null ? "" : props.say(note.said)}
      onRetry={note?.isFailure === true ? retry : undefined}
    >
      {encoding === null ? null : <EncodingChoice {...encoding} onChoose={props.onEncoding} />}
    </Note>
  );
}

const AUTOMATIC = "";

function EncodingChoice({
  encoding,
  chosen,
  choices,
  onChoose,
}: TextEncodingViewDto & { readonly onChoose: (encoding: TextEncodingDto | null) => void }) {
  const { t } = useTranslation();
  const name = choices.find((choice) => choice.encoding === encoding)?.name;
  const choose = (value: string) =>
    onChoose(choices.find((choice) => choice.encoding === value)?.encoding ?? null);
  return (
    <Select
      aria-label={t("textViewer.encoding.label")}
      className="ml-auto w-auto"
      value={chosen ?? AUTOMATIC}
      onChange={(event) => choose(event.target.value)}
    >
      <option value={AUTOMATIC}>
        {chosen === null
          ? t("textViewer.encoding.automaticAs", { encoding: name })
          : t("textViewer.encoding.automatic")}
      </option>
      {choices.map((choice) => (
        <option key={choice.encoding} value={choice.encoding}>
          {choice.name}
        </option>
      ))}
    </Select>
  );
}

function Note(props: {
  readonly text: string;
  readonly onRetry: (() => void) | undefined;
  readonly children?: ReactNode;
}) {
  const { text, onRetry, children } = props;
  const { t } = useTranslation();
  return (
    <div className="flex min-h-bar flex-wrap items-center gap-2 border-b border-border bg-surface px-3 py-bar-pad text-meta">
      <p role="status" className="m-0 min-w-0">
        {text}
      </p>
      {onRetry === undefined ? null : <Button onClick={onRetry}>{t("textViewer.retry")}</Button>}
      {children}
    </div>
  );
}
