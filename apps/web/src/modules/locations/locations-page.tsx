import { Button, EntryRow, MenuButton, Switch } from "@fdash-app/ui-kit";
import { type AppLocation, placeIcon } from "@fdash-app/web-core";
import { useState } from "react";
import { usePathStyle } from "../../features/paths/path-style-context.tsx";
import type { LocationsState } from "./locations-state.ts";
import { RenameLocationDialog } from "./rename-location-dialog.tsx";

export interface LocationsPageProps {
  readonly runtime: LocationsState;
  /** Every location, the hidden ones included. */
  readonly locations: readonly AppLocation[];
}

/**
 * The settings page "Locations": every location with its name, a switch that shows or hides it and its rename, and the way to add a folder
 * or to remove an added one. A change is saved at once, as every setting is.
 */
export function LocationsPage({ runtime, locations }: LocationsPageProps) {
  const { t } = runtime.host;
  const paths = usePathStyle();
  const [renaming, setRenaming] = useState<string | null>(null);
  const renamed = locations.find((location) => JSON.stringify(location.path) === renaming);
  return (
    <>
      <div className="flex h-(--fd-plugin-row-height) items-center justify-end border-b border-border">
        <Button variant="primary" onClick={() => runtime.add(locations.map((location) => location.path))}>
          {t("locations.add")}
        </Button>
      </div>
      <ul aria-label={t("locations.list")} className="m-0 list-none p-0">
        {locations.map((location) => {
          const { path, label } = location;
          const id = JSON.stringify(path);
          const hidden = location.hidden === true;
          const about = [
            location.removable === true && location.added !== true ? t("locations.removableDisk") : undefined,
            location.added === true ? paths.text(path) : location.volumeName,
            location.originalName === undefined
              ? undefined
              : t("locations.originalName", { name: location.originalName }),
          ].filter((part) => part !== undefined);
          return (
            <EntryRow
              key={id}
              label={label}
              icon={placeIcon(location)}
              tag={location.readOnly ? t("locations.readOnly") : undefined}
              description={about.length === 0 ? undefined : about.join(" · ")}
              state={hidden ? { text: t("locations.hidden"), tone: "muted" } : undefined}
              dimmed={hidden}
            >
              {location.added === true ? (
                <MenuButton
                  label={t("locations.actions", { name: label })}
                  items={[
                    { id: "rename", label: t("locations.rename") },
                    { id: "remove", label: t("locations.remove") },
                  ]}
                  onSelect={(action) => (action === "remove" ? runtime.remove(path) : setRenaming(id))}
                />
              ) : (
                <Button
                  aria-label={t("locations.renameLabel", { name: label })}
                  onClick={() => setRenaming(id)}
                >
                  {t("locations.rename")}
                </Button>
              )}
              <Switch
                label={t("locations.show", { name: label })}
                checked={!hidden}
                onCheckedChange={(shown) => runtime.setHidden(path, !shown)}
              />
            </EntryRow>
          );
        })}
      </ul>
      {renamed === undefined ? null : (
        <RenameLocationDialog runtime={runtime} location={renamed} onClose={() => setRenaming(null)} />
      )}
    </>
  );
}
