import { mkdir, readdir, readFile, writeFile } from "node:fs/promises";
import { join } from "node:path";
import { describe, expect, it } from "vitest";
import { useTestedCore } from "../harness/core.ts";
import { goOn, killAt } from "../harness/killed-job.ts";
import { at, submitOperations } from "../harness/operations.ts";
import { change, jobIn, refusal, stopped, submit, succeeded } from "../harness/requests.ts";
import { previewUndo, startUndo, staysOf } from "../harness/undo.ts";
import { until } from "../harness/until.ts";

/** More file calls than an undo of these files makes. */
const MANY_CALLS = 400;
/** A temporary file of a killed worker, which the server removes on its own time. */
const PARTIAL = ".fdash-partial-";
const TEXTS = { a: "content of a", b: "content of b", c: "content of c" } as const;

/** Wherever an undo is cut off, no file is lost, and it goes on to the same end (ADR-0055). */
describe("an undo", { timeout: 300_000 }, () => {
  const core = useTestedCore({ plugins: true, workerDisk: true, roots: [{ id: "media" }, { id: "other" }] });
  let count = 0;

  /** Text by path, of both roots; folders with `null`. */
  async function treeOf(folder: string): Promise<Record<string, string | null>> {
    const tree: Record<string, string | null> = {};
    for (const root of ["media", "other"]) {
      const top = join(core().root(root), folder);
      const entries = await readdir(top, { recursive: true, withFileTypes: true });
      for (const entry of entries) {
        const path = join(entry.parentPath, entry.name);
        const name = `${root}${path.slice(top.length).replaceAll("\\", "/")}`;
        if (entry.isDirectory()) tree[name] = null;
        else if (!entry.name.startsWith(PARTIAL)) tree[name] = await readFile(path, "utf8");
        else tree[name] = await readFile(path, "utf8").catch(() => "removed meanwhile");
      }
    }
    return Object.fromEntries(Object.entries(tree).sort(([a], [b]) => (a < b ? -1 : 1)));
  }

  /** Files, and a job that makes a folder, moves them into it and writes another one. */
  async function filesAndJob(target: string) {
    count += 1;
    const folder = `undo${count}`;
    for (const root of ["media", "other"]) await mkdir(join(core().root(root), folder));
    await mkdir(join(core().media, folder, "docs"));
    await writeFile(join(core().media, folder, "a"), TEXTS.a);
    await writeFile(join(core().media, folder, "docs", "b"), TEXTS.b);
    await writeFile(join(core().media, folder, "docs", "c"), TEXTS.c);
    const before = await treeOf(folder);
    const operations: Parameters<typeof submitOperations>[1] = [
      { type: "mkdir", path: at(target, folder, "new") },
      { type: "move", from: at("media", folder, "a"), to: at(target, folder, "new", "1") },
      { type: "move", from: at("media", folder, "docs"), to: at(target, folder, "new", "papers") },
      { type: "writeFile", path: at(target, folder, "new", "note"), text: "written" },
    ];
    return { start: () => submitOperations(core(), operations), folder, before };
  }

  async function finishedJob(target: string) {
    const { start, folder, before } = await filesAndJob(target);
    const { id } = await start();
    succeeded(await stopped(core(), id));
    return { id, folder, before };
  }

  it("is refused while another undo of the job has not ended", async () => {
    await core().disk.setFaults();
    const { id, folder, before } = await finishedJob("media");
    const [one, two] = [await previewUndo(core(), id), await previewUndo(core(), id)];
    await core().disk.holdAt({ stopAtCall: "1" });
    const running = await startUndo(core(), one);
    await core().disk.untilHeld();
    const start = (planId: string | undefined) => change(core(), "POST", "/jobs", { planId });
    for (const second of [await change(core(), "POST", `/jobs/${id}/undo`), await start(two.plan?.id)]) {
      const refused = await refusal(second, 409, "CONFLICT");
      expect(refused.details).toMatchObject({ reason: "undoRunning", undoId: running.id });
    }
    // The same plan is the same undo.
    expect((await submit(core(), one.plan?.id ?? "")).id).toBe(running.id);
    await core().disk.killHeld();
    await core().disk.setFaults();
    await jobIn(core(), running.id, "failed");
    succeeded(await stopped(core(), (await startUndo(core(), two)).id));
    expect(await treeOf(folder)).toEqual(before);
  });

  it("leaves what the user does while it is down", async () => {
    let kills = 0;
    for (let call = 1; call < MANY_CALLS; call += 7) {
      await core().disk.setFaults();
      const { id, folder } = await finishedJob("media");
      const preview = await previewUndo(core(), id);
      const killed = await killAt(core(), { stopAtCall: String(call) }, "server", () =>
        startUndo(core(), preview),
      );
      if (killed === undefined) break;
      kills += 1;
      const mine: Record<string, string> = {};
      const put = async (...names: string[]) => {
        await writeFile(join(core().media, folder, ...names), `by the user: ${names.join("/")}`);
        mine[["media", ...names].join("/")] = `by the user: ${names.join("/")}`;
      };
      const down = await treeOf(folder);
      if (!("media/a" in down)) await put("a");
      if ("media/new/papers" in down) await put("new", "papers", "mine");
      if ("media/new" in down) await put("new", "mine");
      await goOn(core(), killed, "server");
      const after = await treeOf(folder);
      expect(after, `killed at call ${call}`).toMatchObject(mine);
      for (const text of Object.values(TEXTS)) expect(Object.values(after), `call ${call}`).toContain(text);
    }
    expect(kills).toBeGreaterThan(3);
  });

  it("leaves a folder in which the user worked before they cancelled the interrupted job", async () => {
    let worked = 0;
    for (let call = 1; call < MANY_CALLS; call += 4) {
      await core().disk.setFaults();
      const { start, folder } = await filesAndJob("media");
      const killed = await killAt(core(), { stopAtCall: String(call) }, "server", start);
      if (killed === undefined) break;
      if (!("media/new/papers" in (await treeOf(folder)))) continue;
      worked += 1;
      await writeFile(join(core().media, folder, "new", "papers", "mine"), "by the user");
      await change(core(), "POST", `/jobs/${killed}/cancel`);
      await jobIn(core(), killed, "cancelled");
      const preview = await previewUndo(core(), killed);
      expect(staysOf(preview), `killed at call ${call}`).toContain(
        `/media/${folder}/new/papers: folderChanged`,
      );
      if (preview.plan !== undefined) succeeded(await stopped(core(), (await startUndo(core(), preview)).id));
      expect(await treeOf(folder)).toMatchObject({ "media/new/papers/mine": "by the user" });
    }
    expect(worked).toBeGreaterThan(0);
  });

  it("is taken back with the file it was removing, also with what the user saved in that", async () => {
    let found = false;
    for (let call = 1; call < MANY_CALLS && !found; call += 1) {
      await core().disk.setFaults();
      count += 1;
      const folder = `undo${count}`;
      const file = (name: string) => join(core().media, folder, name);
      await mkdir(file(""));
      const note = at("media", folder, "note");
      const { id } = await submitOperations(core(), [{ type: "writeFile", path: note, text: "written" }]);
      succeeded(await stopped(core(), id));
      const preview = await previewUndo(core(), id);
      const start = () => startUndo(core(), preview);
      const killed = await killAt(core(), { stopAtCall: String(call) }, "server", start);
      if (killed === undefined) break;
      const aside = (await readdir(file(""))).find((name) => name.startsWith(".fdash-undo-"));
      if (aside === undefined) continue;
      found = true;
      await writeFile(file(aside), "by the user");
      await change(core(), "POST", `/jobs/${killed}/cancel`);
      await jobIn(core(), killed, "cancelled");
      expect(staysOf(await previewUndo(core(), id))).toEqual([`/media/${folder}/${aside}: uncertain`]);
      const back = await stopped(core(), (await startUndo(core(), await previewUndo(core(), killed))).id);
      succeeded(back);
      expect(await readdir(file(""))).toEqual(["note"]);
      expect(await readFile(file("note"), "utf8")).toBe("by the user");
    }
    expect(found).toBe(true);
  });

  it("takes back what an interrupted job did before it was cancelled", async () => {
    let kills = 0;
    let wholly = 0;
    for (let call = 1; call < MANY_CALLS; call += 4) {
      await core().disk.setFaults();
      const { start, folder, before } = await filesAndJob("media");
      const killed = await killAt(core(), { stopAtCall: String(call) }, "server", start);
      if (killed === undefined) break;
      kills += 1;
      await change(core(), "POST", `/jobs/${killed}/cancel`);
      await jobIn(core(), killed, "cancelled");
      const preview = await previewUndo(core(), killed);
      if (preview.plan !== undefined) succeeded(await stopped(core(), (await startUndo(core(), preview)).id));
      const isTidy = (tree: object) => !Object.keys(tree).some((name) => name.includes(PARTIAL));
      const after = await until(() => treeOf(folder), isTidy);
      for (const text of Object.values(TEXTS)) expect(Object.values(after), `call ${call}`).toContain(text);
      if (JSON.stringify(after) === JSON.stringify(before)) wholly += 1;
      // What is not back is named.
      else
        expect(preview.leftOutCount, `killed at call ${call}: ${JSON.stringify(after)}`).toBeGreaterThan(0);
    }
    expect(kills).toBeGreaterThan(3);
    expect(wholly).toBeGreaterThan(kills / 2);
  });

  it.each([
    { victim: "worker", target: "media" },
    { victim: "worker", target: "other" },
    { victim: "server", target: "media" },
    { victim: "server", target: "other" },
  ] as const)(
    "goes on when its $victim is killed at any file call, from '$target'",
    async ({ victim, target }) => {
      // `other` says it is on another device, so the files go back as copies.
      const faults = target === "other" ? { apart: core().root("other") } : undefined;
      // The server takes longer to start again, so it is killed at fewer places.
      const step = victim === "worker" ? 1 : 4;
      let kills = 0;
      for (let call = 1; call < MANY_CALLS; call += step) {
        await core().disk.setFaults(faults);
        const { id, folder, before } = await finishedJob(target);
        const preview = await previewUndo(core(), id);
        expect(preview.leftOut).toEqual([]);
        const start = () => startUndo(core(), preview);
        const killed = await killAt(core(), { stopAtCall: String(call) }, victim, start, faults);
        if (killed === undefined) break;
        kills += 1;
        const texts = Object.values(await treeOf(folder));
        for (const text of Object.values(TEXTS)) expect(texts, `killed at call ${call}`).toContain(text);
        const job = await goOn(core(), killed, victim);
        expect(job.result?.warnings ?? [], `killed at call ${call}`).toEqual([]);
        // Without temporary files, once the server removed them.
        const isBefore = (tree: object) => JSON.stringify(tree) === JSON.stringify(before);
        await until(() => treeOf(folder), isBefore);
      }
      expect(kills).toBeGreaterThan(victim === "worker" ? 20 : 5);
      expect(kills).toBeLessThan(MANY_CALLS / step - 1);
      await core().disk.setFaults();
    },
  );
});
