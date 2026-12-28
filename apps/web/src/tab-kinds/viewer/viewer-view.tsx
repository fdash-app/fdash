import type { VfsPathDto } from "@fdash-app/contracts";
import { VIEWER_HEADER_COMMANDS, viewedName, viewerData } from "@fdash-app/web-core";
import { useTranslation } from "react-i18next";
import { useScreenOf } from "../../features/screens/screens-context.ts";
import { useTextAhead } from "../../features/screens/use-text-ahead.ts";
import { useViewersView } from "../../features/viewers/viewers-context.ts";
import { loadPart } from "../../ui/text-viewer/load-text-part.ts";
import { PageView, type PageViewPlace } from "../page-view.tsx";
import { ScreenTab } from "../screen-view.tsx";

/** The file of a text viewer is on its way while the plugin still starts. */
function TextAhead(props: { readonly tabId: string; readonly pluginId: string; readonly path: VfsPathDto }) {
  useTextAhead({ load: loadPart, ...props });
  return null;
}

/** A viewer's tab. One whose plugin is gone can still be opened with another viewer. */
export function ViewerView(place: PageViewPlace) {
  const { t } = useTranslation();
  const { loaded, viewerOf } = useViewersView();
  const data = viewerData(place.tab);
  const screen = useScreenOf(place.tab);
  const viewer = data === undefined ? undefined : viewerOf(data.viewerId);
  const isGone = data !== undefined && loaded && viewer === undefined;
  if (data === undefined) return null;
  if (screen !== undefined)
    return (
      <>
        {viewer?.reads === "text" ? (
          <TextAhead tabId={place.tab.id} pluginId={screen.pluginId} path={data.path} />
        ) : null}
        <ScreenTab
          {...place}
          name={viewedName(data)}
          screen={screen}
          buttons={VIEWER_HEADER_COMMANDS}
          icon="file"
        />
      </>
    );
  return (
    <PageView
      {...place}
      name={viewedName(data)}
      buttons={VIEWER_HEADER_COMMANDS}
      missing={isGone ? t("viewers.missing") : undefined}
      icon="file"
    />
  );
}
