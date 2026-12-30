import { dirname } from "node:path/posix";
import { programEnvironment } from "./program-environment.ts";
import type { ElectronShell, SystemActions, SystemFailure } from "./system-actions.ts";

/** A child process as far as starting a program needs it. */
export interface StartedProgram {
  once(event: "spawn", listener: () => void): unknown;
  once(event: "error", listener: (error: Error) => void): unknown;
  unref(): void;
}

/** `spawn` of `node:child_process`, without a shell. */
export type SpawnProgram = (
  program: string,
  args: readonly string[],
  options: {
    readonly cwd: string;
    readonly env: Record<string, string>;
    readonly detached: true;
    readonly stdio: "ignore";
  },
) => StartedProgram;

export interface LinuxActionsDeps {
  readonly shell: ElectronShell;
  readonly spawn: SpawnProgram;
  readonly env: Readonly<Record<string, string | undefined>>;
}

/**
 * Linux (and any other Unix): the desktop's programs open and show; a program (`mayRun`, not a
 * script) is started itself, in its folder, and outlives fdash.
 */
export function linuxActions({ shell, spawn, env }: LinuxActionsDeps): SystemActions {
  const start = (path: string): Promise<SystemFailure | undefined> =>
    new Promise((resolve) => {
      try {
        const child = spawn(path, [], {
          cwd: dirname(path),
          env: programEnvironment(env),
          detached: true,
          stdio: "ignore",
        });
        child.once("error", () => resolve("refused"));
        child.once("spawn", () => {
          child.unref();
          resolve(undefined);
        });
      } catch {
        resolve("refused");
      }
    });
  return {
    async open(item) {
      if (item.mayRun) return start(item.osPath);
      // `xdg-open` fails above all when no program is set for the kind of file.
      return (await shell.openPath(item.osPath)) === "" ? undefined : "noDefaultProgram";
    },
    async reveal(item) {
      shell.showItemInFolder(item.osPath);
      return undefined;
    },
  };
}
