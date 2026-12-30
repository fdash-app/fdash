import { Checkbox, ChoiceList, Modal } from "@fdash-app/ui-kit";
import { useState } from "react";
import { useTranslation } from "react-i18next";
import type { useViewerQuestion, ViewerQuestion } from "../features/viewers/use-viewer-question.ts";

export interface OpenWithDialogProps {
  readonly question: ViewerQuestion;
  readonly onChoose: ReturnType<typeof useViewerQuestion>["choose"];
  readonly onDownload: () => void;
  readonly onClose: () => void;
}

/** The choice that downloads the file instead; no viewer has this id (viewer ids hold a dot). */
const DOWNLOAD_CHOICE = "download";

/**
 * Every viewer that opens the file, the default first, then every editor, apart under headings when there are any
 * (ADR-0061), then Download (owner decision 2026-12-22: a file no viewer opens comes here on tap or Enter, so Download
 * is always offered); "Always use" remembers the one chosen, a viewer as a viewer and an editor as an editor.
 */
export function OpenWithDialog({ question, onChoose, onDownload, onClose }: OpenWithDialogProps) {
  const { t } = useTranslation();
  const [always, setAlways] = useState(false);
  const { extension, viewers } = question.matches;
  const editors = question.editors.viewers;
  const isNone = viewers.length === 0 && editors.length === 0;
  const choicesOf = (openers: typeof viewers) =>
    openers.map((opener) => ({
      id: opener.id,
      label: opener.title,
      onSelect: () => onChoose(opener, always),
    }));
  const download = { id: DOWNLOAD_CHOICE, label: t("viewers.download"), onSelect: onDownload };
  return (
    <Modal title={t("viewers.openWithTitle", { name: question.name })} onClose={onClose}>
      {viewers.length === 0 ? <p className="m-0 text-muted-fg">{t("viewers.noViewer")}</p> : null}
      {editors.length === 0 ? (
        <ChoiceList choices={[...choicesOf(viewers), download]} />
      ) : (
        <>
          {viewers.length === 0 ? null : (
            <ChoiceList title={t("viewers.viewersGroup")} choices={choicesOf(viewers)} />
          )}
          <ChoiceList title={t("viewers.editorsGroup")} choices={choicesOf(editors)} />
          <ChoiceList choices={[download]} />
        </>
      )}
      {isNone ? null : extension === "" ? (
        <p className="m-0 text-muted-fg">{t("viewers.noExtension")}</p>
      ) : (
        <Checkbox
          label={t("viewers.alwaysUse", { extension })}
          checked={always}
          onCheckedChange={setAlways}
        />
      )}
    </Modal>
  );
}
