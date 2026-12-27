import { BusyOverlay } from "@fdash-app/ui-kit";
import { useTranslation } from "react-i18next";

/** "Restarting…" over the whole app while fdash restarts (brief 11.11, `useRestart`). */
export function RestartOverlay({ isShown }: { readonly isShown: boolean }) {
  const { t } = useTranslation();
  return isShown ? <BusyOverlay label={t("app.restarting")} /> : null;
}
