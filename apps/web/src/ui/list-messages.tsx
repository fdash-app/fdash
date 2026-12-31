import type { RootDto } from "@fdash-app/contracts";
import { Button, StatusMessage } from "@fdash-app/ui-kit";
import { isRootGone, type TabLocation } from "@fdash-app/web-core";
import { useTranslation } from "react-i18next";
import type { CoreCallError } from "../features/core-call.ts";
import { errorText } from "../features/errors/error-text.ts";

/**
 * What a file list shows when its folder cannot be listed. A folder whose storage is gone (a folder that is not
 * mounted any more) says so and leads to the others.
 */
export function ListFailure({
  location,
  error,
  roots,
  onDownloadCurrent,
  onShowRoots,
}: {
  readonly location: TabLocation;
  readonly error: CoreCallError | undefined;
  readonly roots: readonly RootDto[];
  /** Downloads the file that a link in the path turned out to lead to. */
  readonly onDownloadCurrent: () => void;
  readonly onShowRoots: () => void;
}) {
  const { t } = useTranslation();
  const code = error?.error.kind === "api" ? error.error.code : undefined;
  const isGone = location !== null && code === "NOT_FOUND" && isRootGone(location, roots);
  return (
    <div className="grid content-start justify-items-start gap-3 p-4">
      {isGone ? (
        <StatusMessage tone="error" text={t("panel.rootGone")} detail={t("panel.rootGoneDetail")} />
      ) : (
        <StatusMessage
          tone="error"
          text={t("panel.cannotList")}
          detail={error === undefined ? "" : errorText(t, error.error)}
        />
      )}
      {isGone ? <Button onClick={onShowRoots}>{t("panel.showRoots")}</Button> : null}
      {code === "NOT_A_DIRECTORY" ? <Button onClick={onDownloadCurrent}>{t("panel.download")}</Button> : null}
    </div>
  );
}

/** What the roots overview says in place of its list when fdash has no storage at all. */
export function NoStorage() {
  const { t } = useTranslation();
  return (
    <div className="p-4">
      <StatusMessage tone="info" text={t("panel.noStorage")} detail={t("panel.noStorageDetail")} />
    </div>
  );
}
