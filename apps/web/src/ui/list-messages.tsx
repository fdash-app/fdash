import { Button, StatusMessage } from "@fdash-app/ui-kit";
import { useTranslation } from "react-i18next";
import type { CoreCallError } from "../features/core-call.ts";
import { errorText } from "../features/errors/error-text.ts";

/** What a file list shows when its folder cannot be listed. */
export function ListFailure({
  error,
  onDownloadCurrent,
}: {
  readonly error: CoreCallError | undefined;
  /** Downloads the file that a link in the path turned out to lead to. */
  readonly onDownloadCurrent: () => void;
}) {
  const { t } = useTranslation();
  return (
    <div className="grid content-start justify-items-start gap-3 p-4">
      <StatusMessage
        tone="error"
        text={t("panel.cannotList")}
        detail={error === undefined ? "" : errorText(t, error.error)}
      />
      {error?.error.kind === "api" && error.error.code === "NOT_A_DIRECTORY" ? (
        <Button onClick={onDownloadCurrent}>{t("panel.download")}</Button>
      ) : null}
    </div>
  );
}

/** What the roots overview says above its empty list when fdash has no storage at all. */
export function NoStorage() {
  const { t } = useTranslation();
  return (
    <div className="p-4">
      <StatusMessage tone="info" text={t("panel.noStorage")} detail={t("panel.noStorageDetail")} />
    </div>
  );
}
