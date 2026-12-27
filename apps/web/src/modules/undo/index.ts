/**
 * Undo of finished jobs, the app's half (ADR-0055; web-core `modules/undo` holds the rules, the commands and the job
 * action). The only file other code may import; `modules/registry.ts` does. See web-core's `modules/undo/index.ts` for
 * how to remove the module.
 */
import type { WebModule } from "../web-module.ts";
import { UndoRuntime } from "./undo-runtime.ts";
import { UNDO_STRINGS } from "./undo-strings.ts";

export const UNDO_WEB_MODULE: WebModule = {
  id: "undo",
  strings: UNDO_STRINGS,
  create: (host) => new UndoRuntime(host),
};
