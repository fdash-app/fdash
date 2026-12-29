import type { PluginDto } from "@fdash-app/contracts";
import type { InputMode, Platform } from "@fdash-app/web-core";
import type { TFunction } from "i18next";
import { useCoreClient } from "../core-client-context.tsx";
import { downloadFile } from "../panel/open-file.ts";
import { saveAndSay } from "../settings/save-and-say.ts";
import type { SaveSettings } from "../settings/use-settings.ts";
import type { PostMessage } from "../shell/use-status-messages.ts";
import { useViewerMatches } from "../viewers/use-viewer-matches.ts";
import { useViewerQuestion } from "../viewers/use-viewer-question.ts";
import type { WorkspaceStore } from "../workspace/workspace-store.ts";

/** Another viewer for the file of a window with one tab, in that same window. */
export function useDetachedViewer(deps: {
  readonly t: TFunction;
  readonly plugins: readonly PluginDto[];
  readonly input: InputMode;
  readonly store: WorkspaceStore;
  readonly platform: Pick<Platform, "download">;
  readonly save: SaveSettings;
  readonly post: PostMessage;
}) {
  const { t, plugins, input, store, platform, save, post } = deps;
  const client = useCoreClient();
  const { probedMatches } = useViewerMatches(plugins, input);
  const saveChange = saveAndSay(t, save, post);
  return useViewerQuestion({
    ...{ t, plugins, input, store, probedMatches },
    saveDefaultViewers: (defaultViewers, done) => saveChange({ defaultViewers }, done),
    download: (path) => downloadFile(client, path, (url) => platform.download(url)),
    // Every question here is about the tab of the window.
    show: () => undefined,
  });
}
