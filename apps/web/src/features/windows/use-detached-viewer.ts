import type { PluginDto } from "@fdash-app/contracts";
import type { InputMode, Platform } from "@fdash-app/web-core";
import type { TFunction } from "i18next";
import { useCoreClient } from "../core-client-context.tsx";
import { downloadFile } from "../panel/open-file.ts";
import { saveAndSay } from "../settings/save-and-say.ts";
import type { SaveSettings } from "../settings/use-settings.ts";
import type { PostMessage } from "../shell/use-status-messages.ts";
import { useSystemOpen } from "../system-open/use-system-open.ts";
import { useViewerMatches } from "../viewers/use-viewer-matches.ts";
import { useViewerQuestion } from "../viewers/use-viewer-question.ts";
import type { WorkspaceStore } from "../workspace/workspace-store.ts";

/** Another viewer or an editor for the file of a window with one tab, in that same window. */
export function useDetachedViewer(deps: {
  readonly t: TFunction;
  readonly plugins: readonly PluginDto[];
  readonly input: InputMode;
  readonly store: WorkspaceStore;
  readonly platform: Pick<Platform, "download" | "info" | "openItem">;
  readonly save: SaveSettings;
  readonly post: PostMessage;
}) {
  const { t, plugins, input, store, platform, save, post } = deps;
  const client = useCoreClient();
  const matches = useViewerMatches(plugins, input);
  const saveChange = saveAndSay(t, save, post);
  const system = useSystemOpen({ t, platform, post });
  return useViewerQuestion({
    system,
    ...{ t, plugins, input, store, matches },
    saveDefault: saveChange,
    download: (path) => downloadFile(client, path, (url) => platform.download(url)),
    // Every question here is about the tab of the window.
    show: () => undefined,
  });
}
