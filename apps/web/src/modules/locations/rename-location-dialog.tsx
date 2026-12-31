import { MAX_LOCATION_NAME_LENGTH } from "@fdash-app/contracts";
import { Button, Field, Input, Modal } from "@fdash-app/ui-kit";
import type { AppLocation } from "@fdash-app/web-core";
import { useState } from "react";
import type { LocationsState } from "./locations-state.ts";

export interface RenameLocationDialogProps {
  readonly runtime: LocationsState;
  readonly location: AppLocation;
  readonly onClose: () => void;
}

/** Asks for the user's own name of a location; an empty one goes back to its own name. */
export function RenameLocationDialog({ runtime, location, onClose }: RenameLocationDialogProps) {
  const { t } = runtime.host;
  const [name, setName] = useState(location.label);
  const save = (next: string | null) => {
    runtime.rename(location.path, next, location.originalName ?? location.label);
    onClose();
  };
  return (
    <Modal
      title={t("locations.renameTitle", { name: location.label })}
      onClose={onClose}
      onSubmit={() => save(name)}
      actions={
        <>
          {location.originalName === undefined ? null : (
            <Button onClick={() => save(null)}>{t("locations.original")}</Button>
          )}
          <Button onClick={onClose}>{t("locations.cancel")}</Button>
          <Button type="submit" variant="primary">
            {t("locations.save")}
          </Button>
        </>
      }
    >
      <Field label={t("locations.name")}>
        <Input
          data-autofocus
          value={name}
          maxLength={MAX_LOCATION_NAME_LENGTH}
          autoComplete="off"
          onFocus={(event) => event.target.select()}
          onChange={(event) => setName(event.target.value)}
        />
      </Field>
    </Modal>
  );
}
