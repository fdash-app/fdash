import type { VfsPathDto } from "@fdash-app/contracts";
import { useEffect, useRef } from "react";
import type { loadPart } from "../../ui/text-viewer/load-text-part.ts";
import { useCoreClient } from "../core-client-context.tsx";
import { useViewersView } from "../viewers/viewers-context.ts";
import { openScreenText, screenTextKey } from "./open-screen-text.ts";
import { useScreenClient } from "./screens-context.ts";

/** The first text that a screen draws has this number, in both SDKs. */
const FIRST_VIEW = 1;
/** Nothing is drawn with them: the screen says how it wants its text before that. */
const OPTIONS = { wordWrap: true, lineNumbers: false };

/**
 * Reads the text of a viewer's file while its plugin still starts (`reads: "text"` of the manifest), so that opening one
 * takes a single round trip. The screen takes it up when it draws the text. `load` is always the same function.
 */
export function useTextAhead(options: {
  readonly load: typeof loadPart;
  readonly tabId: string;
  readonly pluginId: string;
  readonly path: VfsPathDto;
}): void {
  const { load, tabId, pluginId } = options;
  const client = useCoreClient();
  const tabs = useViewersView();
  const screen = useScreenClient(tabId);
  const latest = useRef({ ...options, tabs, screen });
  latest.current = { ...options, tabs, screen };
  const file = JSON.stringify(options.path);
  // biome-ignore lint/correctness/useExhaustiveDependencies: `file` stands for the path, which is another object each time.
  useEffect(() => {
    const { path, tabs, screen } = latest.current;
    // Once it is drawn the screen knows itself which text it shows.
    if (screen?.snapshot().view !== undefined) return undefined;
    let isGone = false;
    const open = async () => {
      const code = await load();
      if (isGone) return;
      const slot = { tabId, view: FIRST_VIEW };
      const source = { from: "file", path } as const;
      const how = { options: OPTIONS, first: [], refusal: undefined };
      const { byte, encoding = null } = tabs.fileLeft(tabId, path);
      const place = { key: screenTextKey(pluginId, path, 0), byte, encoding };
      await openScreenText(code, { client, tabs, pluginId, slot, source, ...place, ...how }, () => !isGone);
    };
    // What fails here fails again when the screen draws the text, where it is said.
    open().catch(() => undefined);
    return () => {
      isGone = true;
    };
  }, [load, client, tabId, pluginId, file]);
}
