import { focusFrameHeader, focusIsFree, StatusMessage, ViewerFrame } from "@fdash-app/ui-kit";
import { VIEWER_HEADER_COMMANDS, type ViewerData, viewedName } from "@fdash-app/web-core";
import { useCallback, useEffect, useRef, useState } from "react";
import { useOpenText } from "../../features/shared-text/use-open-text.ts";
import { useViewersView } from "../../features/viewers/viewers-context.ts";
import { TEXT_FONT, TextBody } from "../../ui/shared-text/text-body.tsx";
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
  const { keepPlace } = useViewersView();
  const [measuring, setMeasuring] = useState<HTMLElement | null>(null);
  const { text, options, error } = useOpenText(tab.id, data, measuring, (path, state) =>
    keepPlace(tab.id, data.viewerId, path, state),
  );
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
      tools={<HeaderTools tabId={tab.id} commandIds={VIEWER_HEADER_COMMANDS} />}
    >
      {error === undefined ? null : (
        <div className="grid content-start p-4">
          <StatusMessage tone="error" text="The text viewer did not start" detail={error} />
        </div>
      )}
      {text === undefined ? null : (
        <TextBody key={text.key} name={name} text={text} wordWrap={options.wordWrap} ref={place} />
      )}
      <pre
        ref={setMeasuring}
        aria-hidden="true"
        className={`invisible m-0 h-0 overflow-hidden whitespace-pre-wrap wrap-anywhere ${TEXT_FONT}`}
      />
    </ViewerFrame>
  );
}
