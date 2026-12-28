import { spawn } from "node:child_process";
import { once } from "node:events";
import { mkdtemp } from "node:fs/promises";
import { join } from "node:path";
import { fileURLToPath, pathToFileURL } from "node:url";
import { removePath } from "@fdash-app/dev/remove-path";
import { describe, expect, it } from "vitest";

const here = fileURLToPath(new URL(".", import.meta.url));

/** Starts a "core" that never ends by itself, says its process id and then waits, or fails. */
const script = (folder: string, then: string) => `
  import { startCore } from ${JSON.stringify(pathToFileURL(join(here, "core-target.ts")).href)};
  const command = [process.execPath, "-e", "process.on('SIGINT', () => {}); setInterval(() => {}, 1000)"];
  const spec = { kind: "start", command, cwd: ".", port: 1, extraEnv: {} };
  const core = await startCore(spec, ${JSON.stringify(folder)}, []);
  process.stdout.write(String(core.pid));
  ${then}
`;

const isAlive = (pid: number) => {
  try {
    process.kill(pid, 0);
    return true;
  } catch {
    return false;
  }
};

/** On Windows the core shares the console, so a Ctrl+C reaches it. */
describe.skipIf(process.platform === "win32")("a core whose starter ends", () => {
  it.each([
    ["by Ctrl+C", "setInterval(() => {}, 1000);", "SIGINT"],
    ["by a runner that gives up", "setInterval(() => {}, 1000);", "SIGTERM"],
    ["by an error", "setTimeout(() => { throw new Error('expected'); }, 50);", undefined],
  ] as const)("ends too, %s", async (_, then, signal) => {
    const parent = join(here, "../../../.test-tmp");
    const folder = await mkdtemp(join(parent, "end-with-us-"));
    const args = ["--conditions=@fdash-app/source", "--input-type=module", "-e", script(folder, then)];
    const starter = spawn(process.execPath, args, { stdio: ["ignore", "pipe", "ignore"] });
    try {
      const ended = once(starter, "exit");
      const [said] = (await once(starter.stdout, "data")) as [Buffer];
      const core = Number(said.toString());
      expect(core).toBeGreaterThan(1);
      if (signal !== undefined) starter.kill(signal);
      expect(await ended).toEqual(signal === undefined ? [1, null] : [null, signal]);
      await expect.poll(() => isAlive(core), { timeout: 5_000 }).toBe(false);
    } finally {
      starter.kill("SIGKILL");
      await removePath(folder);
    }
  });
});
