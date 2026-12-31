/**
 * Locations (docs/progress/roots-manager-plan.md), the pure half: hidden places, the user's own names and added folders.
 * The only file other code may import. To remove the module, delete this folder, `apps/web/src/modules/locations/`,
 * `packages/contracts/src/modules/locations/`, its registry lines and its e2e specs and page objects.
 */
export { type LocationControls, locationCommands } from "./location-commands.ts";
export {
  presentLocations,
  withLocationAdded,
  withLocationHidden,
  withLocationName,
  withLocationRemoved,
} from "./location-records.ts";
export { LOCATIONS_MODULE } from "./locations-module.ts";
