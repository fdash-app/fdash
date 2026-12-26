import { VIEWER_HEADER_COMMANDS, viewedName, viewerData } from "@fdash-app/web-core";
import { lazy, Suspense, useState } from "react";
import { useTranslation } from "react-i18next";
import { isSharedText } from "../../features/shared-text/is-shared-text.ts";
import { useViewersView } from "../../features/viewers/viewers-context.ts";
import { PageView, type PageViewPlace } from "../page-view.tsx";

/** Loaded with the first text: whoever opens none does not wait for it. */
const SharedTextView = lazy(async () => ({
  default: (await import("./shared-text-view.tsx")).SharedTextView,
}));

/** A viewer's tab. One whose plugin is gone can still be opened with another viewer. */
export function ViewerView(place: PageViewPlace) {
  const { t } = useTranslation();
  const { loaded, viewerOf } = useViewersView();
  // The focus may be asked for while the view of a text is on its way.
  const [firstToken] = useState(place.focusToken);
  const data = viewerData(place.tab);
  if (data === undefined) return null;
  if (isSharedText(data.viewerId))
    return (
      <Suspense fallback={null}>
        <SharedTextView {...place} data={data} firstToken={firstToken} />
      </Suspense>
    );
  const missing = loaded && viewerOf(data.viewerId) === undefined ? t("viewers.missing") : undefined;
  return (
    <PageView
      {...place}
      name={viewedName(data)}
      buttons={VIEWER_HEADER_COMMANDS}
      missing={missing}
      icon="file"
    />
  );
}
