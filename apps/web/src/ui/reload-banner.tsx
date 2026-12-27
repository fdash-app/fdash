import { Banner } from "@fdash-app/ui-kit";
import { useTranslation } from "react-i18next";

export interface ReloadBannerProps {
  /** fdash has restarted, and the page stayed although it was to be loaded again. */
  readonly hasRestarted: boolean;
  /** A newer build is running on the server. */
  readonly isSuggested: boolean;
  readonly onReload: () => void;
  /** Reloads also a page that has an unsent text. */
  readonly onReloadAnyway: () => void;
}

/**
 * Offers to load the page again, and says why. After a restart it has told the user to copy their text first, so the button then
 * loads the page whatever is unsent: the desktop app asks nobody, and the user could not leave the old page.
 */
export function ReloadBanner({ hasRestarted, isSuggested, onReload, onReloadAnyway }: ReloadBannerProps) {
  const { t } = useTranslation();
  if (!hasRestarted && !isSuggested) return null;
  const message = hasRestarted ? t("app.restartedMessage") : t("app.reloadMessage");
  return (
    <Banner
      message={message}
      actionLabel={t("app.reload")}
      onAction={hasRestarted ? onReloadAnyway : onReload}
    />
  );
}
