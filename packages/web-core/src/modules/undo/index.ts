/**
 * Undo of finished jobs (ADR-0055): a job that ended offers Undo on its chip, its row and its outcome card, and
 * `Ctrl+Z` in a file list takes the last one back, always through a preview. The public API of the module; everything
 * else in this folder is internal (AGENTS.md "Features are modules"). The core's part is `rust/modules/undo`, its
 * contract `packages/contracts/src/modules/undo`.
 *
 * Removing the module: delete these folders and `apps/web/src/modules/undo`, the lines that name `undo` where the
 * modules are wired in, the e2e specs `e2e/*-undo.spec.ts` with their page objects `e2e/pages/undo-*.ts` and the
 * conformance files `undo*.ts`. `pnpm check:module-removal undo` proves the rest.
 */
export {
  lastUndoable,
  type UndoContext,
  type UndoControls,
  undoCommands,
} from "./undo-commands.ts";
export { UNDO_MODULE } from "./undo-module.ts";
export { type UndoOutcome, undoOutcome } from "./undo-outcome.ts";
export { canUndo, type UndoState, undoStateOf } from "./undo-state.ts";
