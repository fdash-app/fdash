/**
 * The list of unsaved changes, the app's half (ADR-0061; web-core `modules/unsaved-changes` holds the rules and the
 * command). The only file other code may import; `modules/registry.ts` does. See web-core's
 * `modules/unsaved-changes/index.ts` for how to remove the module.
 */
import type { WebModule } from "../web-module.ts";
import { UnsavedRuntime } from "./unsaved-runtime.ts";
import { UNSAVED_STRINGS } from "./unsaved-strings.ts";

export const UNSAVED_CHANGES_WEB_MODULE: WebModule = {
  id: "unsaved-changes",
  strings: UNSAVED_STRINGS,
  create: (host) => new UnsavedRuntime(host),
};
