import type { VfsPathDto } from "@fdash-app/contracts";
import type { ModuleHost } from "../web-module.ts";

/** What the module's page and dialog need of the runtime. */
export interface LocationsState {
  readonly host: ModuleHost;
  /** Asks for a folder with the folder picker and adds it; `listed` are the places there already. */
  readonly add: (listed: readonly VfsPathDto[]) => void;
  /** Takes an added folder off the list; no file is touched. */
  readonly remove: (path: VfsPathDto) => void;
  readonly setHidden: (path: VfsPathDto, hidden: boolean) => void;
  /** Gives a place the user's name; `null` or an empty one goes back to `original`. */
  readonly rename: (path: VfsPathDto, name: string | null, original: string) => void;
}
