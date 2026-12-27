import { VIEWER_HEADER_COMMANDS, viewedName, viewerData } from "@fdash-app/web-core";
import { useEffect, useState } from "react";
import { useTranslation } from "react-i18next";
import { isSharedText } from "../../features/shared-text/is-shared-text.ts";
import { useViewersView } from "../../features/viewers/viewers-context.ts";
import { PageView, type PageViewPlace } from "../page-view.tsx";

type SharedTextModule = typeof import("./shared-text-view.tsx");

let sharedText: SharedTextModule | undefined;

/**
 * The view of a text, loaded with the first one: whoever opens none does not wait for it. Not with `Suspense`, which
 * holds what comes back 300 ms.
 */
function useSharedText(isWanted: boolean): SharedTextModule | undefined {
  const [loaded, setLoaded] = useState(sharedText);
  useEffect(() => {
    if (!isWanted || loaded !== undefined) return;
    void import("./shared-text-view.tsx").then((module) => {
      sharedText = module;
      setLoaded(module);
    });
  }, [isWanted, loaded]);
  return loaded;
}

/** A viewer's tab. One whose plugin is gone can still be opened with another viewer. */
export function ViewerView(place: PageViewPlace) {
  const { t } = useTranslation();
  const { loaded, viewerOf } = useViewersView();
  // The focus may be asked for while the view of a text is on its way.
  const [firstToken] = useState(place.focusToken);
  const data = viewerData(place.tab);
  const isShared = data !== undefined && isSharedText(data.viewerId);
  const shared = useSharedText(isShared);
  if (data === undefined) return null;
  if (isShared)
    return shared === undefined ? null : (
      <shared.SharedTextView {...place} data={data} firstToken={firstToken} />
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
