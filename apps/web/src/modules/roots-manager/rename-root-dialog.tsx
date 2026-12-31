import { MAX_ROOT_NAME_LENGTH } from "@fdash-app/contracts";
import { Button, Field, Input, Modal } from "@fdash-app/ui-kit";
import type { AppRoot } from "@fdash-app/web-core";
import { useState } from "react";
import type { RootsManagerState } from "./roots-manager-state.ts";

export interface RenameRootDialogProps {
  readonly runtime: RootsManagerState;
  readonly root: AppRoot;
  readonly onClose: () => void;
}

/** Asks for the user's own name of a root; an empty one goes back to the configured name. */
export function RenameRootDialog({ runtime, root, onClose }: RenameRootDialogProps) {
  const { t } = runtime.host;
  const [name, setName] = useState(root.label);
  const save = (next: string | null) => {
    runtime.rename(root.path.rootId, next, root.configuredLabel ?? root.label);
    onClose();
  };
  return (
    <Modal
      title={t("rootsManager.renameTitle", { name: root.label })}
      onClose={onClose}
      onSubmit={() => save(name)}
      actions={
        <>
          {root.configuredLabel === undefined ? null : (
            <Button onClick={() => save(null)}>{t("rootsManager.original")}</Button>
          )}
          <Button onClick={onClose}>{t("rootsManager.cancel")}</Button>
          <Button type="submit" variant="primary">
            {t("rootsManager.save")}
          </Button>
        </>
      }
    >
      <Field label={t("rootsManager.name")}>
        <Input
          data-autofocus
          value={name}
          maxLength={MAX_ROOT_NAME_LENGTH}
          autoComplete="off"
          onFocus={(event) => event.target.select()}
          onChange={(event) => setName(event.target.value)}
        />
      </Field>
    </Modal>
  );
}
