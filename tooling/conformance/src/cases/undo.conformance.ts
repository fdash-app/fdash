import { appendFile, mkdir, readdir, readFile, rename, rm, rmdir, writeFile } from "node:fs/promises";
import { dirname, join } from "node:path";
import { setTimeout } from "node:timers/promises";
import { describe, expect, it } from "vitest";
import { ageJobs } from "../harness/aged-job.ts";
import { useTestedCore } from "../harness/core.ts";
import { at, submitOperations, type TestOperation } from "../harness/operations.ts";
import {
  answer,
  change,
  getJob,
  jobIn,
  makePlan,
  refusal,
  retry,
  stopped,
  submit,
  succeeded,
} from "../harness/requests.ts";
import { previewUndo, startUndo, staysOf, undo } from "../harness/undo.ts";

/** What takes a finished job back, whoever planned it (ADR-0055). */
describe("the undo of a job", () => {
  const core = useTestedCore({ plugins: true, roots: [{ id: "media" }, { id: "other" }] });
  const file = (...names: string[]) => join(core().media, ...names);
  const media = (...names: string[]) => at("media", ...names);
  let count = 0;

  /** A folder of its own for each case. */
  async function folderWith(files: Readonly<Record<string, string>>): Promise<string> {
    count += 1;
    const folder = `case${count}`;
    await mkdir(file(folder));
    for (const [name, content] of Object.entries(files)) {
      await mkdir(dirname(file(folder, name)), { recursive: true });
      await writeFile(file(folder, name), content);
    }
    return folder;
  }

  const namesIn = async (folder: string) =>
    (await readdir(file(folder), { recursive: true })).map((name) => name.replaceAll("\\", "/")).sort();

  async function done(operations: readonly TestOperation[], policy: "ask" | "overwrite" = "ask") {
    const { id } = await submitOperations(core(), operations, policy);
    const job = await stopped(core(), id);
    succeeded(job);
    return job;
  }

  it("puts everything where it was, and says so before it does", async () => {
    const folder = await folderWith({ "a.txt": "a", "b.txt": "b", "docs/c.txt": "c" });
    await mkdir(join(core().root("other"), folder));
    const before = await namesIn(folder);
    const job = await done([
      { type: "mkdir", path: media(folder, "new") },
      { type: "move", from: media(folder, "a.txt"), to: media(folder, "new", "1.txt") },
      { type: "writeFile", path: media(folder, "new", "a.nfo"), text: "about" },
      { type: "move", from: media(folder, "docs"), to: at("other", folder, "docs") },
      { type: "move", from: media(folder, "b.txt"), to: at("other", folder, "b.txt") },
    ]);
    expect([job.undoable, job.undoes]).toEqual([true, undefined]);
    const after = await namesIn(folder);

    const preview = await previewUndo(core(), job.id);
    expect(await namesIn(folder)).toEqual(after);
    expect([preview.leftOut, preview.leftOutCount, preview.lostOthers]).toEqual([[], 0, []]);
    expect(preview.plan?.operations.at(-1)).toEqual({ type: "delete", path: media(folder, "new") });
    const { id } = await startUndo(core(), preview);
    const undone = await stopped(core(), id);
    succeeded(undone);
    expect([undone.undoes, undone.label]).toEqual([job.id, job.label]);
    expect(undone.result?.itemsSkipped).toBeUndefined();
    expect(await namesIn(folder)).toEqual(before);
    expect(await readFile(file(folder, "docs", "c.txt"), "utf8")).toBe("c");
  });

  it("takes back a move that the user made", async () => {
    const folder = await folderWith({ "a.txt": "a", "to/x": "" });
    const move = await makePlan(core(), "transfer", {
      sources: [media(folder, "a.txt")],
      targetDir: media(folder, "to"),
      kind: "move",
      conflictPolicy: "ask",
    });
    const { id } = await submit(core(), move.id);
    succeeded(await stopped(core(), id));
    expect(await namesIn(folder)).toEqual(["to", "to/a.txt", "to/x"]);
    await undo(core(), id);
    expect(await namesIn(folder)).toEqual(["a.txt", "to", "to/x"]);
  });

  it("leaves what changed, is gone or whose old name is taken, and says why", async () => {
    const names = ["changed", "gone", "taken", "same"];
    const folder = await folderWith({ ...Object.fromEntries(names.map((name) => [name, name])), "to/x": "" });
    const job = await done(
      names.map((name) => ({ type: "move", from: media(folder, name), to: media(folder, "to", name) })),
    );
    await appendFile(file(folder, "to", "changed"), " by the user");
    await rm(file(folder, "to", "gone"));
    await writeFile(file(folder, "taken"), "new");
    const preview = await previewUndo(core(), job.id);
    expect(staysOf(preview).sort()).toEqual([
      `/media/${folder}/to/changed: changed`,
      `/media/${folder}/to/gone: gone`,
      `/media/${folder}/to/taken: nameTaken`,
    ]);
    expect(preview.leftOutCount).toBe(3);
    expect(preview.plan?.operations).toHaveLength(1);
    expect((await undo(core(), job.id)).undoesPartly).toBe(true);
    expect(await namesIn(folder)).toEqual(["same", "taken", "to", "to/changed", "to/taken", "to/x"]);
    expect(await readFile(file(folder, "to", "changed"), "utf8")).toBe("changed by the user");
  });

  it("looks again right before each change", async () => {
    const folder = await folderWith({ a: "a", b: "b", "to/x": "" });
    const job = await done(
      ["a", "b"].map((name) => ({
        type: "move",
        from: media(folder, name),
        to: media(folder, "to", name),
      })),
    );
    const preview = await previewUndo(core(), job.id);
    expect(preview.leftOut).toEqual([]);
    await appendFile(file(folder, "to", "a"), " by the user");
    const undone = await stopped(core(), (await startUndo(core(), preview)).id);
    succeeded(undone);
    expect([undone.result?.itemsSkipped, undone.result?.warnings?.length]).toEqual([1, 1]);
    expect(await namesIn(folder)).toEqual(["b", "to", "to/a", "to/x"]);
  });

  it("leaves a folder that the user made under the name of the one the job made", async () => {
    const folder = await folderWith({});
    const { id } = await done([{ type: "mkdir", path: media(folder, "Trip") }]);
    const preview = await previewUndo(core(), id);
    await rmdir(file(folder, "Trip"));
    // The clock of a disk goes in steps, and nobody does both within one.
    await setTimeout(50);
    await mkdir(file(folder, "Trip"));
    const undone = await stopped(core(), (await startUndo(core(), preview)).id);
    expect(undone.result?.itemsSkipped).toBe(1);
    expect(await namesIn(folder)).toEqual(["Trip"]);
    expect((await previewUndo(core(), id)).plan).toBeUndefined();
  });

  it("names what a job copied, and that a moved file replaced another one", async () => {
    const folder = await folderWith({ a: "a", b: "b", "to/a": "older" });
    const job = await done(
      [
        { type: "copy", from: media(folder, "b"), to: media(folder, "to", "b") },
        { type: "move", from: media(folder, "a"), to: media(folder, "to", "a") },
      ],
      "overwrite",
    );
    const preview = await previewUndo(core(), job.id);
    expect(staysOf(preview)).toEqual([`/media/${folder}/to/b: copied`]);
    expect(preview.lostOthers).toEqual([0]);
    // What never goes back is no reason to offer the undo again.
    expect((await undo(core(), job.id)).undoesPartly).toBeUndefined();
    expect(await namesIn(folder)).toEqual(["a", "b", "to", "to/b"]);
  });

  it("can be undone itself, and then nothing is left of the first job to undo", async () => {
    const folder = await folderWith({ a: "a", "to/x": "" });
    const job = await done([{ type: "move", from: media(folder, "a"), to: media(folder, "to", "a") }]);
    const undone = await undo(core(), job.id);
    expect(undone.undoable).toBe(true);
    const nothing = await previewUndo(core(), job.id);
    expect([nothing.plan, staysOf(nothing)]).toEqual([undefined, [`/media/${folder}/to/a: gone`]]);
    await undo(core(), undone.id);
    expect(await namesIn(folder)).toEqual(["to", "to/a", "to/x"]);
  });

  it("is refused with the reason for a job that is not over or left nothing that goes back", async () => {
    const folder = await folderWith({ a: "a", b: "b", "to/a": "older" });
    const undoOf = (id: string) => change(core(), "POST", `/jobs/${id}/undo`);
    const { id } = await submitOperations(core(), [
      { type: "move", from: media(folder, "a"), to: media(folder, "to", "a") },
    ]);
    const asking = await jobIn(core(), id, "waitingInput");
    expect(asking.undoable).toBeUndefined();
    const notEnded = await refusal(await undoOf(id), 409, "INVALID_TRANSITION");
    expect(notEnded.details).toMatchObject({ reason: "notEnded" });
    await change(core(), "POST", `/jobs/${id}/cancel`);
    await jobIn(core(), id, "cancelled");

    const copied = await done([{ type: "copy", from: media(folder, "b"), to: media(folder, "c") }]);
    expect(copied.undoable).toBeUndefined();
    const nothing = await refusal(await undoOf(copied.id), 501, "UNSUPPORTED");
    expect(nothing.details).toMatchObject({ reason: "nothingToUndo" });
    await refusal(await undoOf("unknown"), 404, "NOT_FOUND");
  });

  it("leaves out the steps the user does not want, and says so", async () => {
    const folder = await folderWith({ a: "a", b: "b", "to/x": "" });
    const job = await done(
      ["a", "b"].map((name) => ({
        type: "move",
        from: media(folder, name),
        to: media(folder, "to", name),
      })),
    );
    const { plan } = await previewUndo(core(), job.id);
    if (plan === undefined) throw new Error("Nothing goes back");
    // The last operation goes back first.
    const undone = await stopped(core(), (await submit(core(), plan.id, [0])).id);
    succeeded(undone);
    expect([undone.undoesPartly, undone.result?.itemsSkipped]).toEqual([true, undefined]);
    expect(await namesIn(folder)).toEqual(["a", "to", "to/b", "to/x"]);
  });

  it("gives a file the old case of its name back", async () => {
    const folder = await folderWith({ "Name.txt": "a" });
    const renamed = await makePlan(core(), "rename", {
      path: media(folder, "Name.txt"),
      newName: "name.TXT",
    });
    const { id } = await submit(core(), renamed.id);
    succeeded(await stopped(core(), id));
    expect(await namesIn(folder)).toEqual(["name.TXT"]);
    expect((await undo(core(), id)).result?.itemsSkipped).toBeUndefined();
    expect(await namesIn(folder)).toEqual(["Name.txt"]);
  });

  it("runs once, however often its plan is started", async () => {
    const folder = await folderWith({ a: "a", "to/x": "" });
    const job = await done([{ type: "move", from: media(folder, "a"), to: media(folder, "to", "a") }]);
    const preview = await previewUndo(core(), job.id);
    const [one, two] = await Promise.all([startUndo(core(), preview), startUndo(core(), preview)]);
    expect(two.id).toBe(one.id);
    succeeded(await stopped(core(), one.id));
    expect((await startUndo(core(), preview)).id).toBe(one.id);
    expect(await namesIn(folder)).toEqual(["a", "to", "to/x"]);
  });

  it("is for the retry of a job that failed, which has the steps of both", async () => {
    const folder = await folderWith({ a: "a", b: "b", "to/b": "older" });
    const { id } = await submitOperations(
      core(),
      ["a", "b"].map((name) => ({
        type: "move",
        from: media(folder, name),
        to: media(folder, "to", name),
      })),
    );
    // What it moves goes away while it asks.
    const asking = await jobIn(core(), id, "waitingInput");
    await rename(file(folder, "b"), file(folder, "elsewhere"));
    await answer(core(), asking, "overwrite");
    await jobIn(core(), id, "failed");
    await rename(file(folder, "elsewhere"), file(folder, "b"));
    const again = await retry(core(), id);
    await answer(core(), await jobIn(core(), again.id, "waitingInput"), "overwrite");
    succeeded(await stopped(core(), again.id));
    const refused = await refusal(await change(core(), "POST", `/jobs/${id}/undo`), 409, "CONFLICT");
    expect(refused.details).toMatchObject({ reason: "retried" });
    await undo(core(), again.id);
    expect(await namesIn(folder)).toEqual(["a", "b", "to"]);
  });

  it("is refused for a job without records and for one with too many", async () => {
    const folder = await folderWith({ a: "a", b: "b", "to/x": "" });
    const move = (name: string) =>
      done([{ type: "move", from: media(folder, name), to: media(folder, "to", name) }]);
    const [old, large] = [await move("a"), await move("b")];
    await ageJobs(core(), [{ id: old.id }, { id: large.id, steps: 150_000 }]);
    expect((await getJob(core(), old.id)).undoable).toBe(false);
    for (const [id, reason] of [
      [old.id, "noRecords"],
      [large.id, "tooLarge"],
    ] as const) {
      const { details } = await refusal(await change(core(), "POST", `/jobs/${id}/undo`), 501, "UNSUPPORTED");
      expect(details).toMatchObject({ reason });
    }
  });

  it("keeps a folder with something new in it, also one that was renamed by hand", async () => {
    const folder = await folderWith({ "docs/a": "a", "to/x": "" });
    const job = await done([{ type: "move", from: media(folder, "docs"), to: media(folder, "to", "docs") }]);
    await writeFile(file(folder, "to", "docs", "new"), "new");
    expect(staysOf(await previewUndo(core(), job.id))).toEqual([`/media/${folder}/to/docs: folderChanged`]);
    await rename(file(folder, "to", "docs"), file(folder, "mine"));
    expect(staysOf(await previewUndo(core(), job.id))).toEqual([`/media/${folder}/to/docs: gone`]);
    expect((await getJob(core(), job.id)).undoable).toBe(true);
  });
});
