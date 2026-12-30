/**
 * "Unsaved changes": what the editors of plugins typed and nobody saved, in one list with Open and
 * Discard (ADR-0061). A module, as fdash works without the list: the changes are kept by the core and
 * shown at the file and at its tab. The public API of the module; everything else in this folder is
 * internal (AGENTS.md "Features are modules"). The core's `/changed-files` routes are core APIs the
 * module calls.
 *
 * Removing the module: delete this folder and `apps/web/src/modules/unsaved-changes`, the lines that
 * name `unsaved-changes` in `modules/registry.ts` and `modules/index.ts` here and in
 * `apps/web/src/modules/registry.ts`, and the e2e specs `e2e/*-unsaved-changes.spec.ts` with their page
 * object `e2e/pages/unsaved-changes-list.ts`. `pnpm check:module-removal unsaved-changes` proves the rest.
 */

export { type UnsavedChangesControls, unsavedChangesCommands } from "./unsaved-changes-commands.ts";
export { UNSAVED_CHANGES_MODULE } from "./unsaved-changes-module.ts";
export { listedChanges, withChangedFile } from "./unsaved-list.ts";
