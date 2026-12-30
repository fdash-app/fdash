import {
  CHANGED_FILE_MAX_BYTES,
  CHANGED_TEXT_MAX_BYTES,
  type ScreenElementOf,
  type ScreenTextEditNews,
  type ScreenTone,
} from "@fdash-app/contracts";
import { Button, TextEditArea, type TextEditHandle } from "@fdash-app/ui-kit";
import type { ChangedText, ChangedTextView, TextNotice } from "@fdash-app/web-core";
import { useCallback, useEffect, useRef, useState, useSyncExternalStore } from "react";
import { useTranslation } from "react-i18next";
import { useScreenChangedTexts } from "../../features/screens/screens-context.ts";
import { readOnly } from "../../features/screens/use-screen-text.ts";
import { useScreenTextEdit } from "../../features/screens/use-screen-text-edit.ts";
import { useViewersView } from "../../features/viewers/viewers-context.ts";
import { loadEditPart } from "../text-viewer/load-text-part.ts";
import { type Drawn, useDrawing } from "./drawing.ts";
import type { PartPlace } from "./screen-blocks.tsx";
import { ScreenTextView } from "./screen-text-view.tsx";
import { Note, textBox } from "./text-note.tsx";
import { useAskedFocus } from "./use-asked-focus.ts";
import { useTones } from "./use-tones.ts";

type Props = Drawn<ScreenElementOf<"textEdit">> & PartPlace;

/** Always the same objects. */
const ONLY_READ = {
  readOnly: { state: "readOnly" },
  tooLarge: { state: "tooLarge" },
} as const satisfies Record<string, ScreenTextEditNews>;

/**
 * A text to edit, which fdash keeps, undoes and saves itself (ADR-0061); the plugin says how it is drawn, and hears how it is. Where it
 * cannot be edited it is the text that `textView` draws.
 */
export function ScreenTextEdit(props: Props) {
  const { element } = props;
  const { tabId } = useDrawing();
  const { texts } = useScreenChangedTexts();
  // What is not saved yet stays in sight, whatever the plugin says.
  const isUnsaved = useSyncExternalStore(
    texts.subscribe,
    () => texts.known({ tabId, element: element.id, path: element.path })?.isUnsaved === true,
  );
  if (element.readOnly === true && !isUnsaved)
    return <ScreenTextView {...props} element={readOnly(element)} edit={ONLY_READ.readOnly} />;
  return <EditedText {...props} />;
}

function EditedText({ element, ...place }: Props) {
  const { t } = useTranslation();
  const { tabId, pluginId, session, texts } = useDrawing();
  const words = useNoticeWords();
  const tone = useTones();
  const { text, news, found, notice, acts, state, key, answer } = useScreenTextEdit({
    load: loadEditPart,
    element,
    tabId,
    pluginId,
    plugin: session(),
    changed: useScreenChangedTexts(),
    say: words,
  });
  /** What has the focus of the element: the text, or what stands for it. */
  const focusable = useRef<Pick<HTMLElement, "focus">>(null);
  const hadFocus = useRef(false);
  useAskedFocus(element.id, focusable);
  // What stands for the text had the focus until it came.
  const placeholder = useCallback((next: HTMLDivElement | null) => {
    const before = focusable.current;
    if (next === null && before instanceof HTMLElement)
      hadFocus.current = before.ownerDocument.activeElement === before;
    focusable.current = next;
  }, []);
  const { view } = element;
  const { fills = false } = place;
  useEffect(
    () => (text === undefined ? undefined : texts.show(view, { edited: text }, fills)),
    [texts, view, text, fills],
  );
  const drawn = useCallback(
    (handle: TextEditHandle | null) => {
      if (handle === null || text === undefined) return undefined;
      focusable.current = handle;
      handle.whenComposed(() => handle.reveal(text.selection));
      const undraw = text.drawn(handle);
      if (hadFocus.current) handle.focus();
      hadFocus.current = false;
      return () => {
        undraw();
        if (focusable.current === handle) focusable.current = null;
      };
    },
    [text],
  );

  const note =
    notice === undefined ? null : (
      <Note text={words(notice)} tone={tone(TONES[notice.is] ?? "warning")}>
        {acts.length > 0 && (
          <div className="flex flex-wrap gap-2">
            {acts.map((act) => (
              <Button
                key={act}
                onClick={() => {
                  // The button goes with what it answers, and the focus was on it.
                  focusable.current?.focus({ preventScroll: true });
                  answer(act);
                }}
              >
                {t(`textEdit.act.${act}`)}
              </Button>
            ))}
          </div>
        )}
      </Note>
    );
  if (state === "tooLarge" || state === "readOnly")
    return (
      <ScreenTextView {...place} element={readOnly(element)} edit={ONLY_READ[state]}>
        {note}
      </ScreenTextView>
    );
  return (
    <div className={textBox(place)}>
      {note}
      <div className="min-h-0 flex-1">
        {text === undefined || news === undefined ? (
          <div
            ref={placeholder}
            role="document"
            aria-label={element.label}
            aria-busy={state === "opening"}
            // biome-ignore lint/a11y/noNoninteractiveTabindex: it holds the focus for the text that comes.
            tabIndex={0}
            className="size-full outline-none"
          />
        ) : (
          <Area
            key={key}
            label={element.label}
            text={text}
            wrap={element.wrap === true}
            isRead={state !== "editing"}
            found={found}
            onDrawn={drawn}
          />
        )}
      </div>
    </div>
  );
}

function Area(props: {
  readonly label: string;
  readonly text: ChangedText;
  readonly wrap: boolean;
  readonly isRead: boolean;
  readonly found: ChangedTextView["found"];
  readonly onDrawn: (handle: TextEditHandle | null) => (() => void) | undefined;
}) {
  const { label, text, wrap, isRead, found, onDrawn } = props;
  const { t } = useTranslation();
  const [handle, setHandle] = useState<TextEditHandle | null>(null);
  useEffect(() => onDrawn(handle), [onDrawn, handle]);
  return (
    <TextEditArea
      ref={setHandle}
      label={label}
      description={t("textEdit.description")}
      initialText={text.text}
      wrap={wrap}
      readOnly={isRead}
      found={found}
      onInput={(input) => text.typed(input)}
      onSelect={(selection) => text.selected(selection)}
      onUndo={() => text.turn("undo")}
      onRedo={() => text.turn("redo")}
    />
  );
}

/** What is no trouble. */
const TONES: Partial<Record<TextNotice["is"], ScreenTone>> = {
  otherTime: "info",
  elsewhere: "info",
  tooLarge: "info",
  readOnly: "info",
  notOpened: "error",
  notSaved: "error",
};

/** What fdash says of a text. */
function useNoticeWords(): (notice: TextNotice) => string {
  const { t } = useTranslation();
  const { formats } = useViewersView();
  return (notice) => {
    switch (notice.is) {
      case "notOpened":
        return notice.why === undefined
          ? t("textEdit.notice.notReached")
          : t("textEdit.notice.notOpened", { why: notice.why });
      case "tooLarge":
        return t("textEdit.notice.tooLarge", { most: formats.size(CHANGED_FILE_MAX_BYTES) });
      case "readOnly":
        return notice.since === undefined
          ? t("textEdit.notice.readOnly")
          : t("textEdit.notice.readOnlyChanges", { when: formats.date(notice.since) });
      case "otherTime":
        return t("textEdit.notice.otherTime", { when: formats.date(notice.since) });
      case "elsewhere":
      case "taken":
      case "discarded":
      case "ofBytes":
      case "notThere":
        return t(`textEdit.notice.${notice.is}`);
      case "changed":
        return t(notice.canKeep ? "textEdit.notice.changed" : "textEdit.notice.changedNoText");
      case "lacking": {
        const encoding = notice.encoding.replace("utf", "UTF").replace("iso", "ISO").replace("w", "W");
        return t("textEdit.notice.lacking", { encoding, letters: notice.letters.join(" ") });
      }
      case "tooLong":
      case "notReplaced":
        return t(`textEdit.notice.${notice.is}`, { most: formats.size(CHANGED_TEXT_MAX_BYTES) });
      case "notKept":
        return notice.why === undefined
          ? t("textEdit.notice.notKeptAway")
          : t("textEdit.notice.notKept", { why: notice.why });
      case "notSaved":
        return t("textEdit.notice.notSaved", {
          why: notice.why ?? t(`textEdit.notSaved.${notice.reason}`),
        });
      case "gone":
        return t(notice.canSave ? "textEdit.notice.gone" : "textEdit.notice.goneOnlyHere");
    }
  };
}
