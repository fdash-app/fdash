import { Button, Notice } from "@fdash-app/ui-kit";
import { useTranslation } from "react-i18next";
import { newsText } from "../../features/screens/news-text.ts";
import { type Press, useDrawing } from "./drawing.ts";

/** A question before a press went, as what it was about did, and nothing was done. */
export function DroppedQuestion({ press, onClose }: { readonly press: Press; readonly onClose: () => void }) {
  const { t } = useTranslation();
  const { label, name = label } = press.button;
  return (
    <Notice
      tone="error"
      text={t("screens.questionDropped", { label: name })}
      actions={<Button onClick={onClose}>{t("screens.close")}</Button>}
    />
  );
}

/** What fdash itself has to tell about the screen, until the user puts it away. */
export function ScreenNotices() {
  const { t } = useTranslation();
  const { view, typing } = useDrawing();
  return view.notices.map((notice) => (
    <Notice
      key={`notice ${notice.n}`}
      tone="error"
      text={newsText(t, notice)}
      actions={<Button onClick={() => typing()?.forget(notice.n)}>{t("screens.close")}</Button>}
    />
  ));
}
