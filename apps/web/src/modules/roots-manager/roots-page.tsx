import { Button, EntryRow, Switch } from "@fdash-app/ui-kit";
import type { AppRoot } from "@fdash-app/web-core";
import { useState } from "react";
import { RenameRootDialog } from "./rename-root-dialog.tsx";
import type { RootsManagerState } from "./roots-manager-state.ts";

export interface RootsPageProps {
  readonly runtime: RootsManagerState;
  /** Every root, the hidden ones included. */
  readonly roots: readonly AppRoot[];
}

/**
 * The settings page "Locations": every root with its name, a switch that shows or hides it and its rename.
 * A change is saved at once, as every setting is.
 */
export function RootsPage({ runtime, roots }: RootsPageProps) {
  const { t } = runtime.host;
  const [renaming, setRenaming] = useState<string | null>(null);
  const renamed = roots.find((root) => root.path.rootId === renaming);
  return (
    <>
      <ul aria-label={t("rootsManager.list")} className="m-0 list-none p-0">
        {roots.map((root) => {
          const id = root.path.rootId;
          const hidden = root.hidden === true;
          const about = [
            root.volumeName,
            root.configuredLabel === undefined
              ? undefined
              : t("rootsManager.originalName", { name: root.configuredLabel }),
          ].filter((part) => part !== undefined);
          return (
            <EntryRow
              key={id}
              label={root.label}
              tag={root.capabilities.writable ? undefined : t("rootsManager.readOnly")}
              description={about.length === 0 ? undefined : about.join(" · ")}
              state={hidden ? { text: t("rootsManager.hidden"), tone: "muted" } : undefined}
              dimmed={hidden}
            >
              <Button
                aria-label={t("rootsManager.renameLabel", { name: root.label })}
                onClick={() => setRenaming(id)}
              >
                {t("rootsManager.rename")}
              </Button>
              <Switch
                label={t("rootsManager.show", { name: root.label })}
                checked={!hidden}
                onCheckedChange={(shown) => runtime.setHidden(id, !shown)}
              />
            </EntryRow>
          );
        })}
      </ul>
      {renamed === undefined ? null : (
        <RenameRootDialog runtime={runtime} root={renamed} onClose={() => setRenaming(null)} />
      )}
    </>
  );
}
