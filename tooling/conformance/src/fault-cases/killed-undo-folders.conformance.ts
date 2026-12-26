import { existsSync } from "node:fs";
import { mkdir, readdir, rmdir, writeFile } from "node:fs/promises";
import { join } from "node:path";
import { setTimeout as pause } from "node:timers/promises";
import { describe, expect, it } from "vitest";
import { useTestedCore } from "../harness/core.ts";
import { goOn, killAt } from "../harness/killed-job.ts";
import { at, submitOperations } from "../harness/operations.ts";
import { stopped, succeeded } from "../harness/requests.ts";
import { previewUndo, startUndo, staysOf, undo } from "../harness/undo.ts";

/** More file calls than an undo of these few items makes. */
const MANY_CALLS = 60;
/** The clock of a disk goes in steps; within one, nothing tells a new folder from the one before (file-jobs.md). */
const CLOCK_STEP_MS = 50;

/** An undo makes folders for itself. One of the user at the same place is never taken for it (ADR-0055). */
describe("a folder of the user where an undo makes one", { timeout: 300_000 }, () => {
  const core = useTestedCore({ plugins: true, workerDisk: true, roots: [{ id: "media" }, { id: "other" }] });

  async function finished(operations: Parameters<typeof submitOperations>[1]): Promise<string> {
    const { id } = await submitOperations(core(), operations);
    succeeded(await stopped(core(), id));
    return id;
  }

  /** The user's own empty folder, also in place of an empty one of the undo; one with a file in it is left alone. */
  async function putTheirs(folder: string): Promise<"nothing" | "replaced" | "in use"> {
    const isThere = existsSync(folder);
    if (isThere && (await readdir(folder)).length > 0) return "in use";
    if (isThere) await rmdir(folder);
    await pause(CLOCK_STEP_MS);
    await mkdir(folder, { recursive: true });
    return isThere ? "replaced" : "nothing";
  }

  it.each(["worker", "server"] as const)("stays when it came while the %s was down", async (victim) => {
    const faults = { apart: core().root("other") };
    const seen = { nothing: 0, replaced: 0, "in use": 0 };
    for (let call = 1; call < MANY_CALLS; call += 1) {
      const folder = `${victim}${call}`;
      await core().disk.setFaults(faults);
      await mkdir(join(core().media, folder, "a"), { recursive: true });
      await writeFile(join(core().media, folder, "a", "file"), "text");
      await mkdir(join(core().root("other"), folder));
      // The folder `new` is gone from this disk after the job, so its undo makes it for a moment.
      const id = await finished([
        { type: "mkdir", path: at("media", folder, "a", "new") },
        { type: "move", from: at("media", folder, "a", "file"), to: at("media", folder, "a", "new", "file") },
        { type: "move", from: at("media", folder, "a"), to: at("other", folder, "a") },
      ]);
      const preview = await previewUndo(core(), id);
      const start = () => startUndo(core(), preview);
      const killed = await killAt(core(), { stopAtCall: String(call) }, victim, start, faults);
      if (killed === undefined) break;
      const theirs = join(core().media, folder, "a", "new");
      const put = await putTheirs(theirs);
      seen[put] += 1;
      const job = await goOn(core(), killed, victim);
      expect(existsSync(theirs), `call ${call}: ${JSON.stringify(job.result)}`).toBe(put !== "in use");
      const names = JSON.stringify(job.result?.warnings ?? []);
      // The undo had done with its own one before the last calls.
      if (names !== "[]") expect(names).toContain(`/media/${folder}/a`);
    }
    expect(seen.nothing).toBeGreaterThan(0);
    expect(seen.replaced).toBeGreaterThan(0);
  });

  it("stays when the undo of an undo found it, and that is taken back too", async () => {
    let made = 0;
    for (let call = 1; call < MANY_CALLS; call += 1) {
      const folder = `again${call}`;
      await core().disk.setFaults();
      await mkdir(join(core().media, folder));
      const theirs = join(core().media, folder, "Trip");
      const first = await undo(
        core(),
        await finished([{ type: "mkdir", path: at("media", folder, "Trip") }]),
      );
      const preview = await previewUndo(core(), first.id);
      const start = () => startUndo(core(), preview);
      const killed = await killAt(core(), { stopAtCall: String(call) }, "server", start);
      if (killed === undefined) break;
      if (existsSync(theirs)) continue;
      made += 1;
      await mkdir(theirs);
      await goOn(core(), killed, "server");
      const last = await previewUndo(core(), killed);
      expect(last.plan, `call ${call}: ${JSON.stringify(staysOf(last))}`).toBeUndefined();
      expect(existsSync(theirs)).toBe(true);
    }
    expect(made).toBeGreaterThan(0);
  });
});
