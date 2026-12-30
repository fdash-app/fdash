import type { ChangedFileDto } from "@fdash-app/contracts";
import { Button, EntryRow, Modal } from "@fdash-app/ui-kit";
import { type PathStyle, viewedName } from "@fdash-app/web-core";
import type { TFunction } from "i18next";
import { usePathStyle } from "../../features/paths/path-style-context.tsx";

export interface UnsavedListDialogActions {
  readonly close: () => void;
  /** Opens the file in its editor, where its changes are. */
  readonly openFile: (file: ChangedFileDto) => void;
  /** Asks before the changes go; `null` returns to the list. */
  readonly ask: (file: ChangedFileDto | null) => void;
  readonly discard: (file: ChangedFileDto) => void;
}

export interface UnsavedListDialogProps {
  readonly t: TFunction;
  readonly files: readonly ChangedFileDto[];
  /** The file whose changes are about to be discarded; `null`: the list shows. */
  readonly asked: ChangedFileDto | null;
  /** The ids of the files that an open client shows now. */
  readonly inUse: ReadonlySet<string>;
  readonly actions: UnsavedListDialogActions;
}

const folderOf = ({ path }: ChangedFileDto, paths: PathStyle) =>
  paths.text({ ...path, segments: path.segments.slice(0, -1) });

/** The files with unsaved changes, each with Open and Discard; Discard asks first, with the focus on Cancel. */
export function UnsavedListDialog({ t, files, asked, inUse, actions }: UnsavedListDialogProps) {
  const paths = usePathStyle();
  if (asked !== null) {
    const name = viewedName(asked);
    return (
      <Modal
        key="ask"
        role="alertdialog"
        title={t("unsavedList.confirmTitle", { name })}
        onClose={() => actions.ask(null)}
        actions={
          <>
            <Button data-autofocus onClick={() => actions.ask(null)}>
              {t("unsavedList.cancel")}
            </Button>
            <Button variant="danger" onClick={() => actions.discard(asked)}>
              {t("unsavedList.confirm")}
            </Button>
          </>
        }
      >
        <p className="m-0">{t("unsavedList.keptOnDisk")}</p>
        {inUse.has(asked.id) ? <p className="m-0">{t("unsavedList.inUse")}</p> : null}
      </Modal>
    );
  }
  return (
    <Modal
      key="list"
      title={t("unsavedList.title")}
      onClose={() => actions.close()}
      actions={<Button onClick={() => actions.close()}>{t("unsavedList.close")}</Button>}
    >
      {files.length === 0 ? (
        <p role="status" className="m-0">
          {t("unsavedList.none")}
        </p>
      ) : (
        <ul aria-label={t("unsavedList.list")} className="m-0 list-none p-0">
          {files.map((file) => {
            const name = viewedName(file);
            return (
              <EntryRow key={file.id} label={name} description={folderOf(file, paths)}>
                <Button
                  size="sm"
                  aria-label={t("unsavedList.openFile", { name })}
                  onClick={() => actions.openFile(file)}
                >
                  {t("unsavedList.open")}
                </Button>
                <Button
                  size="sm"
                  aria-label={t("unsavedList.discardFile", { name })}
                  onClick={() => actions.ask(file)}
                >
                  {t("unsavedList.discard")}
                </Button>
              </EntryRow>
            );
          })}
        </ul>
      )}
    </Modal>
  );
}
