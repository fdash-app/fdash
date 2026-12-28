import type { PluginDto, StagedPluginDto } from "@fdash-app/contracts";
import { BackEntry, Button, Checkbox, FormError, Modal } from "@fdash-app/ui-kit";
import { stagedPermissions, stagedTitle } from "@fdash-app/web-core";
import { type MouseEventHandler, useEffect, useState } from "react";
import { useTranslation } from "react-i18next";
import { schedule } from "../../features/schedule.ts";
import { pluginText } from "./plugin-entry.tsx";

/** How long an install may keep its question open (milliseconds): the core only moves the package. */
const LONGEST_INSTALL = 10_000;

/** Leaves out the second click of a double click: it was meant for the confirmation that stood here before. */
function onceRead(answer: () => void): MouseEventHandler {
  return (event) => {
    if (event.detail <= 1) answer();
  };
}

/**
 * The install confirmation (brief 8.8, OQ-4): the checked package's name and version (or the
 * upgrade), what it may do, and the trust statement, including that the browser cannot hold its
 * pages to the network permissions. An update marks what it asks for besides the installed version, a step back to
 * an older version warns, and a plugin that is here from another source asks what becomes of its data (ADR-0047).
 * Nothing is installed before Install. Until the core has answered, nothing closes the dialog: it would look as if that
 * stopped the install. A core that does not answer for long holds nobody up: Cancel then closes the question. When the
 * install fails, the dialog says so and Install tries again.
 */
export function PluginInstallDialog({
  staged,
  installed,
  error,
  installing,
  onConfirm,
  onCancel,
}: {
  readonly staged: StagedPluginDto;
  /** The installed plugin of the same id. */
  readonly installed: PluginDto | undefined;
  /** Why it was not installed when it was confirmed. */
  readonly error: string | null;
  /** It was confirmed, and the core has not answered yet. */
  readonly installing: boolean;
  readonly onConfirm: (keepData: boolean) => void;
  readonly onCancel: () => void;
}) {
  const { t } = useTranslation();
  const [keepData, setKeepData] = useState(false);
  const [slow, setSlow] = useState(false);
  useEffect(() => {
    setSlow(false);
    return installing ? schedule(LONGEST_INSTALL, () => setSlow(true)) : undefined;
  }, [installing]);
  const held = installing && !slow;
  /** How often closing was refused: Back was used up by that, and is there again for the next time. */
  const [refused, setRefused] = useState(0);
  const cancel = () => {
    if (held) setRefused((times) => times + 1);
    else onCancel();
  };
  return (
    <Modal
      title={pluginText(t, stagedTitle(staged))}
      onClose={cancel}
      actions={
        <>
          <Button aria-disabled={held} onClick={onceRead(cancel)}>
            {t("plugins.install.cancel")}
          </Button>
          <Button
            variant="primary"
            aria-disabled={installing}
            onClick={onceRead(() => {
              if (!installing) onConfirm(keepData);
            })}
          >
            {t("plugins.install.confirm")}
          </Button>
        </>
      }
    >
      {refused === 0 ? null : <BackEntry key={refused} onBack={cancel} />}
      {staged.plugin.description === undefined ? null : <p className="mb-3">{staged.plugin.description}</p>}
      <h3 className="m-0 text-base font-semibold">{t("plugins.permissions.title")}</h3>
      <ul className="mb-3 list-disc pl-5">
        {stagedPermissions(staged, installed).map(({ text, added }) => (
          <li key={`${text.key} ${added}`} className={added ? "font-semibold" : undefined}>
            {added
              ? t("plugins.install.newPermission", { permission: pluginText(t, text) })
              : pluginText(t, text)}
          </li>
        ))}
      </ul>
      {staged.downgrade === true ? (
        <p className="mb-3 font-semibold">{t("plugins.install.downgrade")}</p>
      ) : null}
      {staged.otherSource === true ? (
        <div className="mb-3">
          <p className="m-0">{t("plugins.install.otherSource")}</p>
          <Checkbox label={t("plugins.install.keepData")} checked={keepData} onCheckedChange={setKeepData} />
        </div>
      ) : null}
      <p className="m-0">{t("plugins.install.trust")}</p>
      {error === null ? null : <FormError>{error}</FormError>}
    </Modal>
  );
}

/** Removing a plugin (brief 8.4): staged for the restart, its stored data kept unless asked. */
export function PluginRemoveDialog({
  plugin,
  onRemove,
  onCancel,
}: {
  readonly plugin: PluginDto;
  readonly onRemove: (deleteData: boolean) => void;
  readonly onCancel: () => void;
}) {
  const { t } = useTranslation();
  const [deleteData, setDeleteData] = useState(false);
  return (
    <Modal
      title={t("plugins.removal.title", { name: plugin.name })}
      onClose={onCancel}
      actions={
        <>
          <Button onClick={onCancel}>{t("plugins.removal.cancel")}</Button>
          <Button variant="danger" onClick={() => onRemove(deleteData)}>
            {t("plugins.removal.confirm")}
          </Button>
        </>
      }
    >
      <Checkbox
        label={t("plugins.removal.deleteData")}
        checked={deleteData}
        onCheckedChange={setDeleteData}
      />
    </Modal>
  );
}
