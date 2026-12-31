import { LOCATIONS_DATA } from "@fdash-app/contracts";
import type { CoreModule } from "../core-module.ts";
import { locationCommands } from "./location-commands.ts";
import { presentLocations } from "./location-records.ts";

/**
 * Locations as a module (ADR-0031): the user's names, hidden marks and added folders over the storage, and "Hide" in
 * the file menu of a location.
 */
export const LOCATIONS_MODULE: CoreModule = {
  id: "locations",
  menus: [{ menu: "file", entry: "locationChoice.hide", before: "selection.info", onlyWhenEnabled: true }],
  rootPresentations: [{ data: LOCATIONS_DATA, present: presentLocations }],
  commands: locationCommands,
};
