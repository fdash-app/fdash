import { join } from "node:path";
import { type HelperProcess, helperClipboard } from "./helper-clipboard.ts";
import { recordingClipboard } from "./recording-clipboard.ts";
import { RECORD_VARIABLE } from "./system-actions-of.ts";
import type { SystemClipboard } from "./system-clipboard.ts";

export interface SystemClipboardDeps {
  readonly platform: NodeJS.Platform;
  readonly packaged: boolean;
  readonly appDir: string;
  readonly env: Readonly<Record<string, string | undefined>>;
  /** Starts the helper at `executable`, with pipes and no window. */
  readonly spawn: (executable: string) => HelperProcess;
  readonly append: (file: string, line: string) => Promise<void>;
  readonly onProblem: (problem: string) => void;
}

/**
 * The one place that chooses; `undefined` where fdash does not use the system's clipboard (Linux, ADR-0063). As for
 * the system's programs, a packaged app never records in the system's place and runs no helper from outside itself.
 */
export function systemClipboardOf(deps: SystemClipboardDeps): SystemClipboard | undefined {
  const { platform, packaged, appDir, env, spawn, append, onProblem } = deps;
  const record = env[RECORD_VARIABLE];
  if (!packaged && record !== undefined && record !== "") {
    return recordingClipboard((line) => append(record, line));
  }
  if (platform !== "win32") return undefined;
  const name = "fdash-clipboard.exe";
  const named = packaged ? undefined : env.FDASH_DESKTOP_CLIPBOARD_EXECUTABLE;
  const executable = named ?? (packaged ? join(appDir, name) : join(appDir, "rust", "target", "debug", name));
  return helperClipboard({ start: () => spawn(executable), onProblem });
}
