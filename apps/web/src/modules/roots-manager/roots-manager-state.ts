import type { ModuleHost } from "../web-module.ts";

/** What the module's page and dialog need of the runtime. */
export interface RootsManagerState {
  readonly host: ModuleHost;
  readonly setHidden: (rootId: string, hidden: boolean) => void;
  /** Gives a root the user's name; `null` or an empty one goes back to `configured`. */
  readonly rename: (rootId: string, name: string | null, configured: string) => void;
}
