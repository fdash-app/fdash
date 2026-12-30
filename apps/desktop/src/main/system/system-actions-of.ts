import { linuxActions, type SpawnProgram } from "./linux-actions.ts";
import { recordingActions } from "./recording-actions.ts";
import type { ElectronShell, SystemActions } from "./system-actions.ts";
import { windowsActions } from "./windows-actions.ts";

/** Names the file a test reads what the app asked of the system from. */
export const RECORD_VARIABLE = "FDASH_DESKTOP_SYSTEM_RECORD";

export interface SystemActionsDeps {
  readonly platform: NodeJS.Platform;
  readonly packaged: boolean;
  readonly env: Readonly<Record<string, string | undefined>>;
  readonly shell: ElectronShell;
  readonly spawn: SpawnProgram;
  readonly append: (file: string, line: string) => Promise<void>;
}

/** The one place that chooses; a packaged app never records in the system's place. */
export function systemActionsOf(deps: SystemActionsDeps): SystemActions {
  const { platform, packaged, env, shell, spawn, append } = deps;
  const record = env[RECORD_VARIABLE];
  if (!packaged && record !== undefined && record !== "") {
    return recordingActions((line) => append(record, line));
  }
  return platform === "win32" ? windowsActions(shell) : linuxActions({ shell, spawn, env });
}
