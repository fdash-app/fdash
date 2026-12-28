import type { TextOptionsDto, ViewState } from "@fdash-app/contracts";
import type { ViewerData } from "@fdash-app/web-core";
import { useEffect, useMemo, useRef, useState } from "react";
import type { TextLogic } from "../../infrastructure/text-logic/text-logic.ts";
import type { TextAnswers, TextSource, viewerRights } from "../../infrastructure/text-logic/text-source.ts";
import { useCoreClient } from "../core-client-context.tsx";
import { useViewersView } from "../viewers/viewers-context.ts";
import type { OpenText, openText } from "./open-texts.ts";
import type { TextSessionOwner } from "./text-session.ts";
import { useTextOptions } from "./use-text-options.ts";

/** The plugin with the settings of texts. */
const PLUGIN = "text-viewer";
const DEFAULTS: TextOptionsDto = { wordWrap: true, lineNumbers: false };

const byteOf = (state: ViewState | null): number => {
  const byte = typeof state === "object" && state !== null && !Array.isArray(state) ? state.byte : undefined;
  return typeof byte === "number" && Number.isSafeInteger(byte) && byte > 0 ? byte : 0;
};

/** The code that is loaded with the first text. */
export interface TextCode {
  readonly openText: typeof openText;
  readonly TextLogic: Pick<typeof TextLogic, "prepare">;
  readonly TextSource: typeof TextSource;
  readonly viewerRights: typeof viewerRights;
}

export interface OpenedText<Code extends TextCode> {
  /** The text with the code that shows it; `undefined` until both are there. */
  readonly opened: { readonly text: OpenText; readonly code: Code } | undefined;
  readonly owner: TextSessionOwner;
  /** Why the viewer does not work, with the way to begin anew. */
  readonly failure: { readonly why: string; readonly retry: () => void } | undefined;
}

/** The text of a viewer's tab. `load` is always the same function. */
export function useOpenText<Code extends TextCode>(
  load: () => Promise<Code>,
  tabId: string,
  data: ViewerData,
): OpenedText<Code> {
  const client = useCoreClient();
  const view = useViewersView();
  const { options, read, toggle } = useTextOptions(PLUGIN);
  const [opened, setOpened] = useState<OpenedText<Code>["opened"]>();
  const [failed, setFailed] = useState<string>();
  /** How often the text was opened anew: each time with a logic of its own. */
  const [round, setRound] = useState(0);
  const latest = useRef({ options, data, view });
  latest.current = { options, data, view };
  // Not after the settings were read. What fails here fails again below, where it is said.
  useEffect(() => {
    load().then(
      (code) => code.TextLogic.prepare(),
      () => undefined,
    );
  }, [load]);

  const key = JSON.stringify([data.viewerId, data.path, round]);
  useEffect(() => {
    const { options, data, view } = latest.current;
    let isGone = false;
    const { path, state } = data;
    const open = async () => {
      const code = await load();
      if (isGone) return;
      // The file is read whatever the settings say, but shown only as they say.
      const rights = code.viewerRights(client, PLUGIN, path);
      const file = {
        path,
        source: (answers: TextAnswers) => new code.TextSource({ client, rights, ...answers }),
        byte: byteOf(state),
        hasPanels: true,
        options: options ?? DEFAULTS,
      };
      const text = await code.openText({ tabId }, key, file, view, () => !isGone);
      if (text === undefined || isGone) return;
      if (options === undefined) {
        const saved = await read();
        if (isGone) return;
        text.session.tell({ tell: "options", options: saved });
      }
      setOpened({ text, code });
    };
    open().catch((reason: unknown) => isGone || setFailed(String(reason)));
    return () => {
      isGone = true;
      setOpened(undefined);
      setFailed(undefined);
    };
  }, [load, tabId, key, read, client]);

  const session = opened?.text.session;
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
        setOpened(undefined);
        setFailed(String(error));
      },
    }),
    [tabId, toggle, session],
  );
  const { wordWrap, lineNumbers } = options ?? DEFAULTS;
  const isReady = options !== undefined;
  useEffect(() => {
    if (isReady) session?.tell({ tell: "options", options: { wordWrap, lineNumbers } });
  }, [session, isReady, wordWrap, lineNumbers]);
  const failure =
    failed === undefined ? undefined : { why: failed, retry: () => setRound((round) => round + 1) };
  return { opened, owner, failure };
}
