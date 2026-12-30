import { Checkbox, ChoiceList, Modal } from "@fdash-app/ui-kit";
import { useState } from "react";
import { useTranslation } from "react-i18next";
import type { useViewerQuestion, ViewerQuestion } from "../features/viewers/use-viewer-question.ts";

export interface OpenWithDialogProps {
  readonly question: ViewerQuestion;
  readonly onChoose: ReturnType<typeof useViewerQuestion>["choose"];
  readonly onDownload: () => void;
  /** Gives the file to the system's default program; offered when the question says so. */
  readonly onOpenWithSystem: () => void;
  readonly onClose: () => void;
}

/** The choice that downloads the file instead; no viewer has this id (viewer ids hold a dot). */
const DOWNLOAD_CHOICE = "download";
/** The choice of the system's program, likewise no viewer's id. */
const SYSTEM_CHOICE = "system";

/**
 * Every viewer that opens the file, the default first, then every editor, apart under headings when there are any
 * (ADR-0061), then Download (owner decision 2026-12-22: a file no viewer opens comes here on tap or Enter, so Download
 * is always offered); "Always use" remembers the one chosen, a viewer as a viewer and an editor as an editor.
 */
export function OpenWithDialog(props: OpenWithDialogProps) {
  const { question, onChoose, onDownload, onOpenWithSystem, onClose } = props;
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
  const system = { id: SYSTEM_CHOICE, label: t("systemOpen.defaultProgram"), onSelect: onOpenWithSystem };
  const download = { id: DOWNLOAD_CHOICE, label: t("viewers.download"), onSelect: onDownload };
  const others = question.system ? [system, download] : [download];
  return (
    <Modal title={t("viewers.openWithTitle", { name: question.name })} onClose={onClose}>
      {viewers.length === 0 ? <p className="m-0 text-muted-fg">{t("viewers.noViewer")}</p> : null}
      {editors.length === 0 ? (
        <ChoiceList choices={[...choicesOf(viewers), ...others]} />
      ) : (
        <>
          {viewers.length === 0 ? null : (
            <ChoiceList title={t("viewers.viewersGroup")} choices={choicesOf(viewers)} />
          )}
          <ChoiceList title={t("viewers.editorsGroup")} choices={choicesOf(editors)} />
          <ChoiceList choices={others} />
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
