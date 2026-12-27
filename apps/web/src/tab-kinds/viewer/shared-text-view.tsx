import { focusFrameHeader, focusIsFree, ViewerFrame } from "@fdash-app/ui-kit";
import { VIEWER_HEADER_COMMANDS, type ViewerData, viewedName } from "@fdash-app/web-core";
import { useCallback, useEffect, useRef, useState } from "react";
import { useTranslation } from "react-i18next";
import { useOpenText } from "../../features/shared-text/use-open-text.ts";
import { useViewersView } from "../../features/viewers/viewers-context.ts";
import { TextBody } from "../../ui/shared-text/text-body.tsx";
import { HeaderTools } from "../header-tools.tsx";
import type { PageViewPlace } from "../page-view.tsx";

export interface SharedTextViewProps extends PageViewPlace {
  readonly data: ViewerData;
  /** The `focusToken` the tab began with. */
  readonly firstToken: number;
}

/** A tab with a text that fdash draws itself, with the logic it shares with the native app (a trial, ADR-0058). */
export function SharedTextView(props: SharedTextViewProps) {
  const { tab, form, active, focusToken, onFocus, data } = props;
  const { t } = useTranslation();
  const { commandOn, formats } = useViewersView();
  const { text, owner, failure } = useOpenText(tab.id, data);
  // Without another panel Tab goes back to the header, as from the page of a viewer.
  const hasOther = commandOn(tab.id, "panel.focusOther") !== undefined;
  const toHeader = () => header.current !== null && focusFrameHeader(header.current);
  const name = viewedName(data);
  const header = useRef<HTMLElement>(null);
  const [scroller, setScroller] = useState<HTMLElement | null>(null);
  const place = useCallback((element: HTMLElement | null) => setScroller(element), []);

  const isBegun = useRef(false);
  const lastToken = useRef(props.firstToken);
  const isWanted = useRef(false);
  // biome-ignore lint/correctness/useExhaustiveDependencies: a new token asks for the focus; `active` only counts then.
  useEffect(() => {
    const top = header.current;
    if (top === null) return;
    const isAsked = lastToken.current !== focusToken;
    const isFirst = !isBegun.current;
    isBegun.current = true;
    lastToken.current = focusToken;
    if (focusToken !== 0 && (isAsked || (isFirst && active && focusIsFree(top)))) isWanted.current = true;
    if (!isWanted.current) return;
    // Until the text is there keys are not for the list that was left.
    if (scroller === null) focusFrameHeader(top);
    else {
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
      {text === undefined ? null : (
        <TextBody
          key={text.key}
          name={name}
          text={text}
          owner={owner}
          formats={formats}
          onTab={hasOther ? undefined : toHeader}
          ref={place}
        />
      )}
    </ViewerFrame>
  );
}
