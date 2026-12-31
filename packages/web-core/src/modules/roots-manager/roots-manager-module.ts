import { ROOT_CHOICES_DATA } from "@fdash-app/contracts";
import type { CoreModule } from "../core-module.ts";
import { presentRoots } from "./root-choices.ts";
import { rootCommands } from "./root-commands.ts";

/**
 * Locations as a module (ADR-0031): the user's names and hidden marks applied to the roots, and "Hide" in
 * the file menu of a root.
 */
export const ROOTS_MANAGER_MODULE: CoreModule = {
  id: "roots-manager",
  menus: [{ menu: "file", entry: "rootChoice.hide", before: "selection.info", onlyWhenEnabled: true }],
  rootPresentations: [{ data: ROOT_CHOICES_DATA, present: presentRoots }],
  commands: rootCommands,
};
