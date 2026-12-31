/**
 * Locations (the settings page), the app's half (ADR-0031; web-core `modules/roots-manager` holds the rules, contracts
 * `modules/roots-manager` the stored data). The only file other code may import; `modules/registry.ts` does.
 * See web-core's `modules/roots-manager/index.ts` for how to remove the module.
 */
import type { WebModule } from "../web-module.ts";
import { RootsManagerRuntime } from "./roots-manager-runtime.ts";
import { ROOTS_MANAGER_STRINGS } from "./roots-manager-strings.ts";

export const ROOTS_MANAGER_WEB_MODULE: WebModule = {
  id: "roots-manager",
  strings: ROOTS_MANAGER_STRINGS,
  create: (host) => new RootsManagerRuntime(host),
};
