import type { PluginDto } from "@fdash-app/contracts";
import { DEFAULT_INPUT, viewerById } from "@fdash-app/web-core";
import { useQueries, useQueryClient } from "@tanstack/react-query";
import { useEffect, useState } from "react";
import { useCoreClient } from "../../features/core-client-context.tsx";
import { pluginSettingsQuery } from "../../features/plugins/plugin-settings-query.ts";
import { usePluginList } from "../../features/plugins/use-plugin-list.ts";
import { isTextViewer } from "../../features/text-viewer/is-text-viewer.ts";
import { loadPart } from "../../ui/text-viewer/load-text-part.ts";
import type { AheadProps } from "../tab-content.ts";

const NONE: readonly PluginDto[] = [];

/**
 * Loads what viewers need besides the file while the app has nothing else to do, so that the first file waits for
 * nothing but itself: the settings of their plugins, which stay current from then on, and the code that draws texts.
 * Not on a device that is to save data, or on a slow line: there all of it comes with the first file.
 */
export function useViewersAhead(platform: AheadProps["platform"]): void {
  const client = useCoreClient();
  const queryClient = useQueryClient();
  const plugins = usePluginList().data ?? NONE;
  const [isIdle, setIdle] = useState(false);
  const isKnown = plugins.length > 0;
  useEffect(() => {
    if (!isKnown || isIdle || platform.savesData()) return undefined;
    let stop: () => void = () => undefined;
    const isBusy = () => queryClient.isFetching() > 0;
    const wait = () => {
      stop();
      // A folder that is on its way comes first: the cache says when it is there.
      if (isBusy()) stop = queryClient.getQueryCache().subscribe(() => !isBusy() && wait());
      else stop = platform.onIdle(() => (isBusy() ? wait() : setIdle(true)));
    };
    wait();
    return () => stop();
  }, [isKnown, isIdle, platform, queryClient]);

  const viewers = plugins.flatMap((plugin) =>
    (plugin.viewers ?? []).flatMap(({ id }) => viewerById([plugin], id, DEFAULT_INPUT) ?? []),
  );
  const withSettings = viewers.filter(({ id, page }) => page?.settings === true || isTextViewer(id));
  const pluginIds = isIdle ? [...new Set(withSettings.map(({ pluginId }) => pluginId))] : [];
  useQueries({ queries: pluginIds.map((id) => pluginSettingsQuery(client, id)) });

  const hasTexts = isIdle && viewers.some(({ id }) => isTextViewer(id));
  useEffect(() => {
    // What fails here fails again when a text is opened, where it is said.
    if (hasTexts)
      loadPart().then(
        (code) => code.TextLogic.prepare(),
        () => undefined,
      );
  }, [hasTexts]);
}

export function ViewersAhead({ platform }: AheadProps): null {
  useViewersAhead(platform);
  return null;
}
