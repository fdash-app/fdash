/**
 * Locations (the settings page), the app's half (ADR-0031; web-core `modules/locations` holds the rules, contracts
 * `modules/locations` the stored data). The only file other code may import; `modules/registry.ts` does.
 * See web-core's `modules/locations/index.ts` for how to remove the module.
 */
import type { WebModule } from "../web-module.ts";
import { LocationsRuntime } from "./locations-runtime.ts";
import { LOCATIONS_STRINGS } from "./locations-strings.ts";

export const LOCATIONS_WEB_MODULE: WebModule = {
  id: "locations",
  strings: LOCATIONS_STRINGS,
  create: (host) => new LocationsRuntime(host),
};
