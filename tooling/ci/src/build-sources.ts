import { execFile } from "node:child_process";
import { mkdir, mkdtemp, rename, rm, writeFile } from "node:fs/promises";
import { join } from "node:path";
import { promisify } from "node:util";
import type { BuildSources } from "./take-build.ts";

/** What another run built, from the API of GitHub, unpacked below `.test-tmp` and moved into `folder`. */
export function buildSources(api: string, token: string, folder: string): BuildSources {
  const request = async (path: string, timeout: number) => {
    const response = await fetch(`${api}/${path}`, {
      headers: { authorization: `Bearer ${token}`, accept: "application/vnd.github+json" },
      signal: AbortSignal.timeout(timeout),
    });
    if (!response.ok) throw new Error(`GitHub answered ${response.status}`);
    return response;
  };
  return {
    get: async (path) => (await request(path, 20_000)).json(),
    // GitHub redirects to its storage; fetch keeps the token from that other origin.
    download: async (id) =>
      new Uint8Array(await (await request(`actions/artifacts/${id}/zip`, 180_000)).arrayBuffer()),
    async unpack(zip, archive) {
      await mkdir(".test-tmp", { recursive: true });
      const scratch = await mkdtemp(".test-tmp/take-");
      await writeFile(join(scratch, "artifact.zip"), zip);
      // Relative names only: GNU tar takes a drive letter for the name of a computer.
      const run = async (command: string, args: readonly string[]) =>
        (await promisify(execFile)(command, args, { cwd: scratch, maxBuffer: 1 << 26 })).stdout;
      await run("unzip", ["-q", "artifact.zip", archive]);
      const listing = (await run("tar", ["-tf", archive])).split(/\r?\n/).filter((line) => line !== "");
      return {
        listing,
        async keep() {
          await mkdir(folder, { recursive: true });
          await rename(join(scratch, archive), join(folder, archive));
          await rm(scratch, { recursive: true, force: true });
        },
      };
    },
  };
}
