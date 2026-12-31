import { LOCATIONS_DATA, type LocationRecordDto, type VfsPathDto } from "@fdash-app/contracts";
import {
  isRootPath,
  locationCommands,
  sameLocation,
  withLocationAdded,
  withLocationHidden,
  withLocationName,
  withLocationRemoved,
} from "@fdash-app/web-core";
import { createElement } from "react";
import { errorText } from "../../features/errors/error-text.ts";
import type { ModuleHost, ModuleInstance, SettingsModulePage } from "../web-module.ts";
import { LocationsPage } from "./locations-page.tsx";
import type { LocationsState } from "./locations-state.ts";

/**
 * Locations in the shell (ADR-0031): the settings page and "Hide". The records are a document of the
 * per-user data store; the app applies them to the roots itself (`useRoots`).
 */
export class LocationsRuntime implements ModuleInstance, LocationsState {
  readonly host: ModuleHost;
  readonly #records;
  readonly commands: ReturnType<typeof locationCommands>;

  constructor(host: ModuleHost) {
    this.host = host;
    this.#records = host.userData.document(LOCATIONS_DATA);
    this.commands = locationCommands({
      hide: (path) =>
        this.#change((list) => withLocationHidden(list, path, true), host.t("locations.hiddenNotice")),
    });
  }

  readonly subscribe = (listener: () => void): (() => void) => this.#records.subscribe(listener);

  readonly add = (listed: readonly VfsPathDto[]): void => {
    const canChoose = (path: VfsPathDto) =>
      !isRootPath(path) && path.mount === undefined && !listed.some((one) => sameLocation(one, path));
    void this.host.pickFolder({ title: this.host.t("locations.add"), canChoose }).then((path) => {
      if (path !== null) this.#change((list) => withLocationAdded(list, path));
    });
  };

  readonly remove = (path: VfsPathDto): void =>
    this.#change((list) => withLocationRemoved(list, path), this.host.t("locations.removedNotice"));

  readonly setHidden = (path: VfsPathDto, hidden: boolean): void =>
    this.#change((list) => withLocationHidden(list, path, hidden));

  readonly rename = (path: VfsPathDto, name: string | null, original: string): void =>
    this.#change((list) => withLocationName(list, path, name, original));

  readonly settingsPage = (): SettingsModulePage => ({
    id: "locations",
    title: this.host.t("locations.title"),
    hint: this.host.t("locations.hint"),
    subtitle: this.host.t("locations.subtitle"),
    icon: "roots",
    content: ({ locations }) => createElement(LocationsPage, { runtime: this, locations }),
    items: (locations) =>
      locations.map((location) => ({ id: JSON.stringify(location.path), label: location.label })),
  });

  #change(change: (list: readonly LocationRecordDto[]) => LocationRecordDto[], done?: string): void {
    void this.#records.change(change).then((error) => {
      if (error !== null) {
        this.host.notify(
          this.host.t("locations.failed", { message: errorText(this.host.t, error) }),
          "error",
        );
      } else if (done !== undefined) this.host.notify(done);
    });
  }
}
