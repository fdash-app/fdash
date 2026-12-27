import { Banner } from "@fdash-app/ui-kit";
import { useTranslation } from "react-i18next";

export interface ReloadBannerProps {
  /** fdash has restarted, and the page stayed although it was to be loaded again. */
  readonly hasRestarted: boolean;
  /** A newer build is running on the server. */
  readonly isSuggested: boolean;
  readonly onReload: () => void;
}

/** Offers to load the page again, and says why. */
export function ReloadBanner({ hasRestarted, isSuggested, onReload }: ReloadBannerProps) {
  const { t } = useTranslation();
  if (!hasRestarted && !isSuggested) return null;
  const message = hasRestarted ? t("app.restartedMessage") : t("app.reloadMessage");
  return <Banner message={message} actionLabel={t("app.reload")} onAction={onReload} />;
}
