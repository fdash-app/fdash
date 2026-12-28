import { focusFrameHeader, focusFrameHeading, focusIsFree, ViewerFrame } from "@fdash-app/ui-kit";
import { isSureTab, VIEWER_HEADER_COMMANDS, type ViewerData, viewedName } from "@fdash-app/web-core";
import { useCallback, useEffect, useRef, useState } from "react";
import { useTranslation } from "react-i18next";
import { useOpenText } from "../../features/text-viewer/use-open-text.ts";
import { useViewersView } from "../../features/viewers/viewers-context.ts";
import { loadPart } from "../../ui/text-viewer/load-text-part.ts";
import { HeaderTools } from "../header-tools.tsx";
import type { PageViewPlace } from "../page-view.tsx";
import { TextPlace } from "./text-place.tsx";

export interface TextViewProps extends PageViewPlace {
  readonly data: ViewerData;
}

const NOT_SEEN = { opened: undefined, failure: undefined };

/**
 * A tab with a text that fdash draws itself, as WebAssembly says it (ADR-0058). Its header and the place of the text are there at
 * once, and the place holds the focus until the text comes: a dialog that closes meanwhile would give it back to the list the text
 * was opened from, and on a button of the header the next key would press it.
 */
export function TextView(props: TextViewProps) {
  const { tab, form, active, focusToken, onFocus, data } = props;
  const { t } = useTranslation();
  const { commandOn, formats } = useViewersView();
  const text = useOpenText(loadPart, tab.id, data);
  // It is read at once, and seen when it is known to be a text.
  const { opened, failure } = isSureTab(tab) ? text : NOT_SEEN;
  const TextBody = opened?.code.TextBody;
  // Without another panel Tab goes back to the header, as from the page of a viewer.
  const hasOther = commandOn(tab.id, "panel.focusOther") !== undefined;
  const toHeader = () => header.current !== null && focusFrameHeader(header.current);
  const name = viewedName(data);
  const header = useRef<HTMLElement>(null);
  const [scroller, setScroller] = useState<HTMLElement | null>(null);
  const place = useCallback((element: HTMLElement | null) => setScroller(element), []);
  const waiting = useRef<HTMLDivElement>(null);

  const lastToken = useRef<number | null>(null);
  const isWanted = useRef(false);
  // biome-ignore lint/correctness/useExhaustiveDependencies: a new token asks for the focus; `active` only counts then.
  useEffect(() => {
    const top = header.current;
    if (top === null) return;
    const isAsked = lastToken.current !== null && lastToken.current !== focusToken;
    lastToken.current = focusToken;
    // The focus is free at first, and when a text that had it broke or is there again after Retry.
    // Not active: an outdated request, or the user went to the other panel while the text was on its way.
    if (!active) isWanted.current = false;
    else if (focusToken !== 0 && (isAsked || focusIsFree(top))) isWanted.current = true;
    if (!isWanted.current) return;
    // Until the text is there keys are not for the list that was left.
    if (scroller === null) {
      if (waiting.current === null) focusFrameHeading(top);
      else waiting.current.focus({ preventScroll: true });
    } else {
      isWanted.current = false;
      scroller.focus({ preventScroll: true });
    }
  }, [focusToken, scroller]);

  return (
    <ViewerFrame
      form={form}
      active={active}
      title={name}
      headerRef={header}
      {...(onFocus === undefined ? {} : { onFocus })}
      {...(failure === undefined
        ? {}
        : {
            failure: {
              message: t("textViewer.broke", { why: failure.why }),
              retryLabel: t("viewers.retry"),
              onRetry: failure.retry,
            },
          })}
      tools={<HeaderTools tabId={tab.id} commandIds={VIEWER_HEADER_COMMANDS} />}
    >
      {failure !== undefined ? null : opened === undefined || TextBody === undefined ? (
        <TextPlace name={name} ref={waiting} />
      ) : (
        <TextBody
          key={opened.text.key}
          name={name}
          text={opened.text}
          owner={text.owner}
          formats={formats}
          onTab={hasOther ? undefined : toHeader}
          ref={place}
        />
      )}
    </ViewerFrame>
  );
}
