import { formatPathText, type ScreenElementOf } from "@fdash-app/contracts";
import {
  ChangedText,
  type ChangedTextView,
  type NoticeAct,
  type ScreenSession,
  type TextNews,
  type TextNotice,
  viewOf,
} from "@fdash-app/web-core";
import { useEffect, useRef, useState, useSyncExternalStore } from "react";
import type { loadEditPart } from "../../ui/text-viewer/load-text-part.ts";
import type { ChangedTextsView } from "../changed-texts/use-changed-texts.ts";
import { useCoreClient } from "../core-client-context.tsx";
import { schedule } from "../schedule.ts";
import { useViewersView } from "../viewers/viewers-context.ts";

type Element = ScreenElementOf<"textEdit">;

/** The place is kept once the user rests there: it takes a look at the whole text. */
const KEEP_PLACE_MS = 500;

const OPENING: ChangedTextView = {
  state: "opening",
  notice: undefined,
  acts: [],
  news: undefined,
  found: undefined,
};
const opening = () => OPENING;
const never = () => () => undefined;

/** Keeps where the user is in the text, and its encoding once it is another one than it was opened in. */
function keepPlace(text: ChangedText, place: ReturnType<ReturnType<typeof useViewersView>["textPlace"]>) {
  let cancel: (() => void) | undefined;
  let kept = place.byte;
  let encoding = encodingOf(text);
  const keep = () => {
    cancel = undefined;
    if (text.view().news === undefined) return;
    const [byte, now] = [text.byte, encodingOf(text)];
    const isRecoded = encoding !== undefined && now !== undefined && now !== encoding;
    if (byte !== kept || isRecoded) place.keep({ byte, ...(isRecoded ? { encoding: now } : {}) });
    [kept, encoding] = [byte, now ?? encoding];
  };
  const keepNow = () => {
    cancel?.();
    keep();
  };
  const unsubscribe = text.subscribe(() => {
    cancel ??= schedule(KEEP_PLACE_MS, keep);
  });
  // A page that is loaded again goes on in the middle of the word.
  addEventListener("pagehide", keepNow);
  return () => {
    removeEventListener("pagehide", keepNow);
    unsubscribe();
    keepNow();
  };
}

function encodingOf(text: ChangedText) {
  const { news } = text.view();
  return news !== undefined && "encoding" in news ? news.encoding : undefined;
}

/** The text that an element of a described screen edits, and what the plugin hears of it: how it is, and never a letter. */
export function useScreenTextEdit(options: {
  /** Always the same function. */
  readonly load: typeof loadEditPart;
  readonly element: Element;
  readonly tabId: string;
  readonly pluginId: string;
  /** The session that hears of it; `undefined` while the plugin hears nothing. */
  readonly plugin: ScreenSession | undefined;
  readonly changed: ChangedTextsView;
  readonly say: (notice: TextNotice) => string;
}) {
  const { load, element, tabId, pluginId, plugin, changed } = options;
  const { texts } = changed;
  const { view } = element;
  const client = useCoreClient();
  const tabs = useViewersView();
  const latest = useRef({ ...options, tabs });
  latest.current = { ...options, tabs };
  const [round, setRound] = useState(0);
  const file = formatPathText(element.path);
  const key = JSON.stringify([element.id, file, round]);
  const of = { tabId, element: element.id, path: element.path };
  const [known, setKnown] = useState(() => ({ key, text: texts.known(of) }));
  const text = known.key === key ? known.text : undefined;

  useEffect(() => {
    const { element, tabs, changed } = latest.current;
    const { path } = element;
    const of = { tabId, element: element.id, path };
    let isGone = false;
    const open = async () => {
      const code = await load();
      const known = texts.known(of);
      const isNeeded = known === undefined || known.isBroken;
      const logic = isNeeded ? await code.TextEditLogic.start() : undefined;
      if (isGone) return;
      code.closeText({ tabId, view: element.view });
      const text = texts.of(of, (rescued) => {
        if (logic === undefined) throw new Error("The text ended while it was taken up");
        const place = tabs.textPlace(tabId, element.id, path);
        const name = place.view ?? changed.newView();
        if (place.view === undefined) place.keep({ view: name });
        return new ChangedText({
          client,
          logic,
          files: new code.CoreTextFiles(client, pluginId),
          path,
          plugin: pluginId,
          view: viewOf(name, changed.newView()),
          name,
          rescued,
          encoding: place.encoding ?? element.encoding,
          byte: place.byte,
          schedule,
          preview: (plan, before) => latest.current.changed.preview(plan, before),
          onChange: texts.changed,
        });
      });
      setKnown({ key, text });
    };
    const known = texts.known(of);
    if (known === undefined || known.isBroken) open().catch((error: unknown) => isGone || reportError(error));
    else setKnown({ key, text: known });
    return () => {
      isGone = true;
    };
  }, [load, client, texts, tabId, pluginId, key]);

  useEffect(() => (text === undefined ? undefined : texts.shown(text)), [texts, text]);
  useEffect(() => {
    if (text === undefined) return undefined;
    const { element, tabs } = latest.current;
    return keepPlace(text, tabs.textPlace(tabId, element.id, element.path));
  }, [text, tabId]);

  const said = useSyncExternalStore(text?.subscribe ?? never, text?.view ?? opening);
  const isThere = said.news !== undefined;

  const openAnew = () => setRound((round) => round + 1);
  const { encoding } = element;
  const lastEncoding = useRef(encoding);
  // biome-ignore lint/correctness/useExhaustiveDependencies: only another encoding is a wish of the plugin.
  useEffect(() => {
    // What was typed would be read in another way than it was meant: only the user decides that, by saving it first.
    if (lastEncoding.current === encoding || text === undefined || text.isUnsaved || text.isUnsent) return;
    lastEncoding.current = encoding;
    latest.current.tabs.textPlace(tabId, element.id, element.path).keep({ encoding: encoding ?? null });
    texts.drop(text);
    openAnew();
  }, [encoding, text, said]);

  const search = JSON.stringify(element.search);
  // biome-ignore lint/correctness/useExhaustiveDependencies: `search` stands for that of the element.
  useEffect(() => {
    if (isThere) text?.search(latest.current.element.search);
  }, [text, isThere, search]);

  const session = plugin?.texts;
  useEffect(() => {
    if (text === undefined || session === undefined || !isThere) return undefined;
    return session.drawn(view, (act, element) => {
      // The act may come in the same update, and before that is drawn.
      if (element.type === "textEdit") text.search(element.search);
      const line = text.act(act);
      return act.do === "goToLine" ? Promise.resolve({ result: line }) : undefined;
    });
  }, [session, text, isThere, view]);
  useEffect(() => {
    const { say } = latest.current;
    const problem = said.state === "failed" && said.notice !== undefined ? say(said.notice) : undefined;
    // One that is only read is told of by the view that reads it.
    if (session === undefined || said.news?.state === "tooLarge" || said.news?.state === "readOnly") return;
    const news: TextNews = {
      ...(said.news === undefined ? {} : { edit: said.news }),
      ...(problem === undefined ? {} : { problem }),
    };
    session.tell(view, news);
  }, [session, view, said]);

  return {
    text,
    ...said,
    key,
    answer: (act: NoticeAct) => {
      // What the broken one could not keep goes on in the new one.
      if (act === "retry" && text?.isBroken === true) openAnew();
      else text?.answer(act);
    },
  };
}
