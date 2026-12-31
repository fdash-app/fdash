/**
 * The roots manager (docs/progress/roots-manager-plan.md), the pure half: hidden roots and the user's own names.
 * The only file other code may import. To remove the module, delete this folder, `apps/web/src/modules/roots-manager/`,
 * `packages/contracts/src/modules/roots-manager/`, its registry lines and its e2e specs and page objects.
 */
export { presentRoots, withRootHidden, withRootName } from "./root-choices.ts";
export { type RootControls, rootCommands } from "./root-commands.ts";
export { ROOTS_MANAGER_MODULE } from "./roots-manager-module.ts";
