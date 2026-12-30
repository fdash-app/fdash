import type { RootDto } from "@fdash-app/contracts";
import { Button, Modal } from "@fdash-app/ui-kit";
import { tabName, type UnsavedAnswer } from "@fdash-app/web-core";
import { useTranslation } from "react-i18next";
import { useUnsavedQuestion } from "../features/workspace/use-unsaved-question.ts";
import type { WorkspaceStore } from "../features/workspace/workspace-store.ts";

export interface UnsavedDialogProps {
  readonly store: Pick<WorkspaceStore, "unsaved">;
  readonly roots: readonly RootDto[];
}

/** Asks what becomes of the unsaved changes of tabs that are about to close; closed without an answer, the tabs stay. */
export function UnsavedDialog({ store, roots }: UnsavedDialogProps) {
  const { t } = useTranslation();
  const question = useUnsavedQuestion(store);
  if (question === null) return null;
  const { tabs, isBusy, answer } = question;
  const names = tabs.map((tab) => tabName(tab, { roots, rootsLabel: t("panel.roots") }));
  const choice = (id: UnsavedAnswer, text: string) => (
    <Button
      disabled={isBusy}
      {...(id === "save" ? { variant: "primary", "data-autofocus": "" } : {})}
      onClick={() => answer(id)}
    >
      {text}
    </Button>
  );
  return (
    <Modal
      title={t("unsaved.title")}
      onClose={() => answer(null)}
      actions={
        <>
          {choice("discard", t("unsaved.discard"))}
          {choice("keep", t("unsaved.keep"))}
          {choice("save", t("unsaved.save"))}
        </>
      }
    >
      {names.length === 1 ? (
        <p>{t("unsaved.one", { name: names[0] })}</p>
      ) : (
        <>
          <p>{t("unsaved.many")}</p>
          <ul className="list-disc pl-4 wrap-anywhere">
            {tabs.map((tab, index) => (
              <li key={tab.id}>{names[index]}</li>
            ))}
          </ul>
        </>
      )}
      <p className="text-muted-fg">{t("unsaved.keepHelp")}</p>
    </Modal>
  );
}
