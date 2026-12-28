import { VIEWER_HEADER_COMMANDS, viewedName, viewerData } from "@fdash-app/web-core";
import { useTranslation } from "react-i18next";
import { useScreenOf } from "../../features/screens/screens-context.ts";
import { isTextViewer } from "../../features/text-viewer/is-text-viewer.ts";
import { useViewersView } from "../../features/viewers/viewers-context.ts";
import { PageView, type PageViewPlace } from "../page-view.tsx";
import { ScreenTab } from "../screen-view.tsx";
import { TextView } from "./text-view.tsx";

/** A viewer's tab. One whose plugin is gone can still be opened with another viewer. */
export function ViewerView(place: PageViewPlace) {
  const { t } = useTranslation();
  const { loaded, viewerOf } = useViewersView();
  const data = viewerData(place.tab);
  const screen = useScreenOf(place.tab);
  const isGone = data !== undefined && loaded && viewerOf(data.viewerId) === undefined;
  if (data === undefined) return null;
  if (screen !== undefined)
    return (
      <ScreenTab
        {...place}
        name={viewedName(data)}
        screen={screen}
        buttons={VIEWER_HEADER_COMMANDS}
        icon="file"
      />
    );
  if (!isGone && isTextViewer(data.viewerId)) return <TextView {...place} data={data} />;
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
