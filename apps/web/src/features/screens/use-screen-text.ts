import type {
  ScreenElementOf,
  ScreenTextAct,
  ScreenTextEditNews,
  ScreenTextViewAct,
  TextEncodingDto,
  TextToldDto,
} from "@fdash-app/contracts";
import type { ScreenSession, TextAnswer, TextElement, TextNews } from "@fdash-app/web-core";
import { useCallback, useEffect, useMemo, useRef, useState } from "react";
import type { loadPart } from "../../ui/text-viewer/load-text-part.ts";
import type { Say } from "../../ui/text-viewer/said.ts";
import { useCoreClient } from "../core-client-context.tsx";
import type { OpenText } from "../text-viewer/open-texts.ts";
import type { TextSession, TextSessionOwner } from "../text-viewer/text-session.ts";
import { useViewersView, type ViewersView } from "../viewers/viewers-context.ts";
import { fileOf, openScreenText, screenTextKey, type TextPart } from "./open-screen-text.ts";
import { shownViewsOf } from "./shown-views.ts";

type Element = ScreenElementOf<"textView">;

interface Opened {
  readonly text: OpenText;
  readonly code: TextPart;
  /** Of this text alone: as it goes out of sight it says where it was left, and the element shows the next one by then. */
  readonly owner: TextSessionOwner;
  /** Where its place is kept. */
  readonly kept: { place: ReturnType<ViewersView["textPlace"]> };
  /** The user chose the encoding of the text; `null`: the one that its bytes tell. */
  readonly choose: (encoding: TextEncodingDto | null) => void;
}

/** What came of opening the text of a view. */
interface Known {
  readonly view: number;
  readonly key: string;
  readonly opened?: Opened;
  readonly failed?: string;
}

const optionsOf = ({ wrap, lineNumbers, breakLinesAfter }: Element) => ({
  wordWrap: wrap === true,
  lineNumbers: lineNumbers === true,
  ...(breakLinesAfter === undefined ? {} : { breakLinesAfter }),
});

/** One that is edited, as it is read while it cannot be edited. */
export function readOnly(element: TextElement): Element {
  if (element.type === "textView") return element;
  const { id, label, view, key, path, encoding, wrap, search } = element;
  return {
    type: "textView",
    id,
    label,
    view,
    source: { from: "file", path, ...(encoding === undefined ? {} : { encoding }) },
    ...(key === undefined ? {} : { key }),
    ...(wrap === undefined ? {} : { wrap }),
    // Nothing is replaced in one that is only read.
    ...(search === undefined
      ? {}
      : { search: { text: search.text, ...(search.matchCase === true ? { matchCase: true } : {}) } }),
  };
}

const EDITING: ReadonlySet<ScreenTextViewAct["do"]> = new Set([
  "save",
  "undo",
  "redo",
  "toUtf8",
  "replace",
  "replaceAll",
]);
/** Whether it is something that is done with a text that is only read, too. */
export const isRead = (act: ScreenTextViewAct): act is ScreenTextAct => !EDITING.has(act.do);

/** What the plugin says of the view, which does nothing where it says the same as before. */
const toldOf = ({ search, follow }: Element): readonly TextToldDto[] => [
  { tell: "search", text: search?.text ?? null, matchCase: search?.matchCase === true },
  { tell: "follow", isOn: follow === true },
];

const ownOf = ({ source }: Element) => (source.from === "own" ? source.text : undefined);
const isClosed = ({ source }: Element) => source.from === "file" && source.closed === true;
/** The one that the user chose in the screen (`null`: fdash finds it out), where the plugin offers the choice. */
const chosenOf = ({ encoding }: Element) => (encoding === "automatic" ? null : encoding);
/** The encoding that the plugin reads the file in. */
const encodingOf = ({ source }: Element) => (source.from === "file" ? (source.encoding ?? null) : null);
const saidOf = (element: Element) =>
  JSON.stringify([optionsOf(element), toldOf(element), isClosed(element), element.encoding]);

/** Tells a text everything the plugin says of the view, when that is another thing than before. */
function tellerOf(
  session: TextSession,
  refusalOf: (element: Element) => string | undefined,
): (element: Element) => void {
  let last: string | undefined;
  return (element) => {
    const own = ownOf(element);
    if (own !== undefined) session.setText(own);
    const said = saidOf(element);
    if (said === last) return;
    last = said;
    session.refuse(refusalOf(element));
    session.tell({ tell: "options", options: optionsOf(element) });
    const chosen = chosenOf(element);
    if (chosen !== undefined && own === undefined) session.readAs(chosen);
    for (const told of toldOf(element)) session.tell(told);
  };
}

/** The place is another text's or an older one: a reload would go there. */
function keepNow(place: Opened["kept"]["place"], { byte }: TextSession): void {
  if (place.byte !== byte) place.keep({ byte });
}

function keepChosen(place: Opened["kept"]["place"], encoding: TextEncodingDto | null): void {
  if (place.encoding !== encoding) place.keep({ encoding });
}

async function goToLine(session: TextSession, line: number, say: () => Say): Promise<TextAnswer> {
  const arrival = await session.goToLine(line);
  if (arrival.came === "there") return { result: arrival.at };
  const { note } = session.view().frame;
  // It is known where the line is, but what stands there cannot be read.
  const reason = arrival.reason ?? (note?.isFailure === true ? say()(note.said) : undefined);
  if (reason !== undefined) return { error: { code: "IO_ERROR", message: reason } };
  return { error: { code: "CANCELLED", message: "The view went elsewhere" } };
}

/** The text that an element of a described screen shows, from the core or from the plugin, and what the plugin hears of it. */
export function useScreenText(options: {
  readonly load: typeof loadPart;
  readonly element: Element;
  readonly tabId: string;
  readonly pluginId: string;
  /** The session that is drawn, also while the plugin hears nothing. */
  readonly drawn: object | undefined;
  /** The session that hears of it; `undefined` while the plugin hears nothing. */
  readonly plugin: ScreenSession | undefined;
  readonly say: Say;
  /** Told with the news of a text that would be edited: why it is only read. */
  readonly edit?: ScreenTextEditNews | undefined;
  readonly strings: { readonly closed: string; readonly broke: (why: string) => string };
}) {
  const { load, element, tabId, pluginId, plugin, edit, strings } = options;
  const { view, source } = element;
  const client = useCoreClient();
  const tabs = useViewersView();
  const [known, setKnown] = useState<Known>();
  const [round, setRound] = useState(0);
  const lastDrawn = useRef<object>({});
  if (options.drawn !== undefined) lastDrawn.current = options.drawn;
  const views = shownViewsOf(lastDrawn.current);
  // The number of a view says nothing of a text without a file once the screen was opened again.
  const key = screenTextKey(pluginId, fileOf(source) ?? views.number, round);
  const latest = useRef({ ...options, tabs, views });
  latest.current = { ...options, tabs, views };
  // The text of another view, or of the file before, is out of the screen at once, before the next one is there.
  const isOfNow = known?.view === view && known.key === key;
  const { opened, failed }: Pick<Known, "opened" | "failed"> = isOfNow ? known : {};

  // One with a file too, also when the screen is opened again: an own text that comes after it at the element is not the first there.
  useEffect(() => {
    views.show(element.id, view, latest.current.tabs.textPlace(tabId, element.id, null).path);
  }, [views, element.id, view, tabId]);

  const refusalOf = useCallback(
    (element: Element) => (isClosed(element) ? latest.current.strings.closed : undefined),
    [],
  );

  useEffect(() => {
    const { element, tabs, views, pluginId } = latest.current;
    const { source } = element;
    let isGone = false;
    const path = fileOf(source);
    const isFirst = views.show(element.id, view, tabs.textPlace(tabId, element.id, null).path);
    const open = async () => {
      const code = await load();
      if (isGone) return;
      const kept = { place: tabs.textPlace(tabId, element.id, path) };
      const byte = path !== null || isFirst ? kept.place.byte : 0;
      // The user may have chosen that the bytes tell it. A text of the plugin's own has none, whatever was chosen for a file here.
      const left = path === null ? null : kept.place.encoding;
      const chosen = path === null ? undefined : chosenOf(element);
      const encoding = chosen !== undefined ? chosen : left === undefined ? encodingOf(element) : left;
      const how = { options: optionsOf(element), first: toldOf(element), refusal: refusalOf(element) };
      const opening = { client, tabs, pluginId, slot: { tabId, view }, source, key, byte, encoding, ...how };
      const text = await openScreenText(code, opening, () => !isGone);
      if (text === undefined || isGone) return;
      views.kept(element.id);
      keepNow(kept.place, text.session);
      // The app may have opened it before the plugin said how it reads the file.
      text.session.readAs(encoding);
      const owner: TextSessionOwner = {
        onPlace: (byte) => kept.place.keep({ byte }),
        onBroken: (error) => {
          reportError(error);
          // Another one may be shown by now, which is well.
          if (!isGone) setKnown({ view, key, failed: String(error) });
        },
      };
      const choose = (encoding: TextEncodingDto | null) => {
        kept.place.keep({ encoding });
        text.session.readAs(encoding);
      };
      setKnown({ view, key, opened: { text, code, owner, kept, choose } });
    };
    open().catch((reason: unknown) => isGone || setKnown({ view, key, failed: String(reason) }));
    return () => {
      isGone = true;
      setKnown(undefined);
    };
  }, [load, client, tabId, view, key, refusalOf]);

  const session = opened?.text.session;
  const tellAll = useMemo(() => session && tellerOf(session, refusalOf), [session, refusalOf]);
  const [said, own] = [saidOf(element), ownOf(element)];
  // biome-ignore lint/correctness/useExhaustiveDependencies: `said` and `own` stand for what is read of the element.
  useEffect(() => {
    const { element, tabs } = latest.current;
    // One of the plugin's own that stays over a step of the viewer belongs to the next file from now on.
    if (own !== undefined && opened !== undefined) {
      opened.kept.place = tabs.textPlace(tabId, element.id, null);
      views.show(element.id, view, opened.kept.place.path);
      views.kept(element.id);
    }
    tellAll?.(element);
    const chosen = chosenOf(element);
    // So that a page that is loaded again reads the file right at once, before the plugin said how.
    if (chosen !== undefined && own === undefined && opened !== undefined)
      keepChosen(opened.kept.place, chosen);
    if (own !== undefined && opened !== undefined) keepNow(opened.kept.place, opened.text.session);
  }, [tellAll, said, own, opened, tabId, view, views]);

  const texts = plugin?.texts;
  useEffect(() => {
    if (session === undefined || texts === undefined) return undefined;
    const tell = () => {
      const { news, frame } = session.view();
      const { note } = frame;
      const told: TextNews = {
        ...(news === null ? {} : { news }),
        ...(edit === undefined ? {} : { edit }),
        ...(note?.isFailure === true ? { problem: latest.current.say(note.said) } : {}),
      };
      texts.tell(view, told);
    };
    const unsubscribe = session.subscribe(tell);
    const undrawn = texts.drawn(view, (act, element) => {
      // The act may come in the same update, and before that is drawn.
      tellAll?.(readOnly(element));
      if (!isRead(act)) return undefined;
      if (act.do === "goToLine") return goToLine(session, act.line, () => latest.current.say);
      session.tell({ tell: "act", act });
      return undefined;
    });
    tell();
    return () => {
      unsubscribe();
      undrawn();
    };
  }, [session, tellAll, texts, view, edit]);

  const why = failed === undefined ? undefined : strings.broke(failed);
  useEffect(() => {
    if (why !== undefined) texts?.tell(view, { problem: why });
  }, [texts, view, why]);

  return {
    opened,
    failure: why === undefined ? undefined : { why, retry: () => setRound((round) => round + 1) },
  };
}
