import type { ViewState } from "@fdash-app/contracts";
import type { ViewerData } from "@fdash-app/web-core";
import { useEffect, useMemo, useRef, useState } from "react";
import { TextLogic } from "../../infrastructure/text-logic/text-logic.ts";
import { useCoreClient } from "../core-client-context.tsx";
import { useViewersView } from "../viewers/viewers-context.ts";
import { type OpenText, openText } from "./open-texts.ts";
import type { TextSessionOwner } from "./text-session.ts";
import { useTextOptions } from "./use-text-options.ts";

const PLUGIN = "text-viewer";

const byteOf = (state: ViewState | null): number => {
  const byte = typeof state === "object" && state !== null && !Array.isArray(state) ? state.byte : undefined;
  return typeof byte === "number" && Number.isSafeInteger(byte) && byte > 0 ? byte : 0;
};

export interface OpenedText {
  /** `undefined` until it is there. */
  readonly text: OpenText | undefined;
  readonly owner: TextSessionOwner;
  /** Why the viewer does not work, with the way to begin anew. */
  readonly failure: { readonly why: string; readonly retry: () => void } | undefined;
}

/** The text of a viewer's tab. */
export function useOpenText(tabId: string, data: ViewerData): OpenedText {
  const client = useCoreClient();
  const view = useViewersView();
  const { options, toggle } = useTextOptions(PLUGIN);
  const [text, setText] = useState<OpenText>();
  const [failed, setFailed] = useState<string>();
  /** How often the text was opened anew: each time with a logic of its own. */
  const [round, setRound] = useState(0);
  const latest = useRef({ options, data, view });
  latest.current = { options, data, view };
  useEffect(() => TextLogic.prepare(), []);

  const key = JSON.stringify([data.viewerId, data.path, round]);
  const isReady = options !== undefined;
  useEffect(() => {
    const { options, data, view } = latest.current;
    if (!isReady || options === undefined) return undefined;
    let isGone = false;
    const { path, state } = data;
    openText(tabId, key, { client, pluginId: PLUGIN, path, byte: byteOf(state), options }, view).then(
      (open) => isGone || setText(open),
      (reason: unknown) => isGone || setFailed(String(reason)),
    );
    return () => {
      isGone = true;
      setText(undefined);
      setFailed(undefined);
    };
  }, [tabId, key, isReady, client]);

  const session = text?.session;
  const owner = useMemo<TextSessionOwner>(
    () => ({
      onToggle: (option) =>
        void toggle(option).then((isSaved) => isSaved || session?.tell({ tell: "notSaved" })),
      onPlace: (byte) => {
        const { data, view } = latest.current;
        view.keepPlace(tabId, data.viewerId, data.path, { byte });
      },
      onBroken: (error) => {
        reportError(error);
        setText(undefined);
        setFailed(String(error));
      },
    }),
    [tabId, toggle, session],
  );
  const { wordWrap = true, lineNumbers = false } = options ?? {};
  useEffect(() => {
    if (isReady) session?.tell({ tell: "options", options: { wordWrap, lineNumbers } });
  }, [session, isReady, wordWrap, lineNumbers]);
  const failure =
    failed === undefined ? undefined : { why: failed, retry: () => setRound((round) => round + 1) };
  return { text, owner, failure };
}
