import { describe, expect, it, vi } from "vitest";
import type { StartedProgram } from "./linux-actions.ts";
import { programEnvironment } from "./program-environment.ts";
import { RECORD_VARIABLE, type SystemActionsDeps, systemActionsOf } from "./system-actions-of.ts";

/** Nothing here reaches the system: the shell and `spawn` are fakes. */
function setup(platform: NodeJS.Platform, more: Partial<SystemActionsDeps> = {}) {
  const shell = { openPath: vi.fn(async () => ""), showItemInFolder: vi.fn() };
  const spawned: { program: string; args: readonly string[]; cwd: string; shell?: boolean }[] = [];
  const unref = vi.fn();
  const spawn: SystemActionsDeps["spawn"] = (program, args, options) => {
    spawned.push({ program, args, ...options });
    const child: StartedProgram = {
      once: (event: string, listener: (error: Error) => void) => {
        if (event === "spawn") queueMicrotask(() => listener(new Error()));
      },
      unref,
    };
    return child;
  };
  const append = vi.fn(async () => undefined);
  const actions = systemActionsOf({ platform, packaged: true, env: {}, shell, spawn, append, ...more });
  return { actions, shell, spawned, unref, append };
}

const file = { osPath: "/apps/My Tool; rm -rf x", kind: "file" as const, mayRun: false };
const program = { ...file, mayRun: true };

describe("the system's actions", () => {
  it("gives everything to the shell on Windows", async () => {
    const { actions, shell, spawned } = setup("win32");
    expect(await actions.open(program)).toBeUndefined();
    await actions.reveal(file);
    expect(shell.openPath).toHaveBeenCalledWith(program.osPath);
    expect(shell.showItemInFolder).toHaveBeenCalledWith(file.osPath);
    expect(spawned).toEqual([]);
    shell.openPath.mockResolvedValueOnce("Failed to open path");
    expect(await actions.open(file)).toBe("refused");
  });

  it("starts a program itself on Linux, the path as it is, and opens everything else", async () => {
    const { actions, shell, spawned, unref } = setup("linux");
    expect(await actions.open(program)).toBeUndefined();
    expect(spawned).toEqual([
      { program: program.osPath, args: [], cwd: "/apps", env: {}, detached: true, stdio: "ignore" },
    ]);
    expect(unref).toHaveBeenCalled();
    expect(shell.openPath).not.toHaveBeenCalled();
    shell.openPath.mockResolvedValueOnce("no application");
    expect(await actions.open(file)).toBe("noDefaultProgram");
    expect(spawned).toHaveLength(1);
  });

  it("records instead only when the app is not packaged", async () => {
    const env = { [RECORD_VARIABLE]: "/record" };
    const developed = setup("win32", { packaged: false, env });
    await developed.actions.open(file);
    expect(developed.append).toHaveBeenCalledWith("/record", `${JSON.stringify({ how: "open", ...file })}\n`);
    expect(developed.shell.openPath).not.toHaveBeenCalled();
    const packaged = setup("win32", { env });
    await packaged.actions.open(file);
    expect(packaged.append).not.toHaveBeenCalled();
    expect(packaged.shell.openPath).toHaveBeenCalled();
  });
});

describe("the environment of a started program", () => {
  it("leaves out what fdash, the AppImage and Electron added", () => {
    const env = {
      HOME: "/home/u",
      APPDIR: "/tmp/.mount_fd",
      APPIMAGE: "/home/u/fdash.AppImage",
      ARGV0: "fdash",
      LD_LIBRARY_PATH: "/tmp/.mount_fd/usr/lib",
      PATH: "/tmp/.mount_fd/usr/bin:/usr/bin",
      XDG_DATA_DIRS: "/tmp/.mount_fd/usr/share",
      FDASH_VERSION: "1",
      ELECTRON_RUN_AS_NODE: "1",
      CHROME_DESKTOP: "fdash.desktop",
      XDG_CURRENT_DESKTOP: "Unity",
      ORIGINAL_XDG_CURRENT_DESKTOP: "ubuntu:GNOME",
    };
    expect(programEnvironment(env)).toEqual({
      HOME: "/home/u",
      PATH: "/usr/bin",
      XDG_CURRENT_DESKTOP: "ubuntu:GNOME",
    });
  });
});
