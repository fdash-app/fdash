import { rename, rm, writeFile } from "node:fs/promises";
import { join } from "node:path";
import type { ChangedFileDto } from "@fdash-app/contracts";
import { describe, expect, it } from "vitest";
import {
  addEditors,
  addSteps,
  allChanges,
  keepChanges,
  keptText,
  onDisk,
  saveByJob,
  saveChanges,
  sendSave,
  sendSteps,
  step,
} from "../harness/changed-files.ts";
import { type TestedCore, useTestedCore } from "../harness/core.ts";
import { refusal, stopped, succeeded } from "../harness/requests.ts";
import { until } from "../harness/until.ts";
import type { StopPoint } from "../harness/worker-disk.ts";

/** More file calls than the job of a save makes. */
const MANY_CALLS = 200;
const OLD = "abc";
/** The text up to step 1, which is saved, and with step 2, which is typed meanwhile. */
const SAVED = "abcd";
const TYPED = "abcde";

/** The text of the user is saved or still kept, and the file is whole, wherever a save is cut off (ADR-0061). */
describe("a save that is cut off", { timeout: 180_000 }, () => {
  const core = useTestedCore({ plugins: true, workerDisk: true, prepare: addEditors });
  let count = 0;

  async function edited(): Promise<{ readonly name: string; readonly file: ChangedFileDto }> {
    count += 1;
    const name = `file${count}.txt`;
    await writeFile(join(core().media, name), OLD);
    return { name, file: await keepChanges(core(), name, OLD, [step(1, 3, 0, "d")]) };
  }

  /** Holds the job of the save at `point`, types a step meanwhile, and answers the job; none when it ended before. */
  async function heldSave(point: StopPoint, file: ChangedFileDto): Promise<string | undefined> {
    await core().disk.holdAt(point);
    const id = await saveByJob(core(), file, 1);
    const ended = stopped(core(), id).then(() => "ended");
    const held = core()
      .disk.untilHeld()
      .then(() => "held");
    // The one that loses waits until its time is up, and nobody asks it any more.
    for (const waiting of [held, ended]) waiting.catch(() => undefined);
    expect(await addSteps(core(), file, step(2, 4, 0, "e"))).toBe(2);
    return (await Promise.race([held, ended])) === "held" ? id : undefined;
  }

  async function kill(victim: "worker" | "server"): Promise<void> {
    if (victim === "server") await core().kill();
    await core().disk.killHeld();
    await core().disk.setFaults();
    if (victim === "server") await core().startAgain();
  }

  /** What is kept once the core knows how the save ended. */
  const settled = async (file: ChangedFileDto) => {
    const items = await until(
      () => allChanges(core()),
      (all) => all.every(({ saving }) => saving === undefined),
    );
    const kept = items.find(({ id }) => id === file.id);
    if (kept === undefined) throw new Error("The step that was typed during the save is not kept");
    return kept;
  };

  it.each(["worker", "server"] as const)(
    "by a kill of its %s leaves the file whole and the text kept, at every file call",
    async (victim) => {
      const each = victim === "worker" ? 1 : 4;
      let kills = 0;
      for (let call = 1; call < MANY_CALLS; call += each) {
        const { name, file } = await edited();
        const id = await heldSave({ stopAtCall: String(call) }, file);
        if (id === undefined) break;
        kills += 1;
        await kill(victim);
        const found = await onDisk(core(), name);
        expect([OLD, SAVED], `killed at call ${call}`).toContain(found);
        const kept = await settled(file);
        // The core knows by the file what became of the save.
        expect(kept.original.step, `killed at call ${call}`).toBe(found === SAVED ? 1 : 0);
        expect(await keptText(core(), file.id)).toBe(TYPED);
        // The user goes on as if nothing had been.
        expect(await addSteps(core(), file, step(2, 4, 0, "e"), step(3, 5, 0, "f"))).toBe(3);
        succeeded(await stopped(core(), await saveByJob(core(), file, 3)));
        expect(await onDisk(core(), name)).toBe(`${TYPED}f`);
      }
      expect(kills).toBeGreaterThan(victim === "worker" ? 5 : 1);
    },
  );

  it.each([
    { moment: "stopAt", victim: "worker", saved: false },
    { moment: "stopAfter", victim: "worker", saved: true },
    { moment: "stopAt", victim: "server", saved: false },
    { moment: "stopAfter", victim: "server", saved: true },
  ] as const)("at the rename ($moment, $victim) is known by the file", async ({ moment, victim, saved }) => {
    const { name, file } = await edited();
    await heldSave({ [moment]: name } as unknown as StopPoint, file);
    await kill(victim);
    expect(await onDisk(core(), name)).toBe(saved ? SAVED : OLD);
    expect((await settled(file)).original.step).toBe(saved ? 1 : 0);
    expect(await keptText(core(), file.id)).toBe(TYPED);
  });

  it("by a kill of the server right after each request loses no step that was answered", async () => {
    const { file } = await edited();
    for (let number = 2; number < 7; number += 1) {
      expect(await addSteps(core(), file, step(number, number + 2, 0, "x"))).toBe(number);
      await core().kill();
      await core().startAgain();
      expect(await keptText(core(), file.id)).toBe(`abcd${"x".repeat(number - 1)}`);
    }
  });

  it("by a kill of the server while a batch is on its way takes all of it or none, and it once more", async () => {
    const { file } = await edited();
    const batch = Array.from({ length: 2_000 }, (_, index) => step(index + 2, 4 + index, 0, "x"));
    for (const wait of [0, 5, 20]) {
      const sent = sendSteps(core(), file, batch).catch(() => undefined);
      await new Promise((resolve) => setTimeout(resolve, wait));
      await core().kill();
      await sent;
      await core().startAgain();
      expect(["abcd", `abcd${"x".repeat(2_000)}`]).toContain(await keptText(core(), file.id));
    }
    expect(await addSteps(core(), file, ...batch)).toBe(2_001);
    expect(await keptText(core(), file.id)).toBe(`abcd${"x".repeat(2_000)}`);
  });

  it("by a kill of the server at any moment of the request ends saved or kept", async () => {
    for (const wait of [0, 2, 5, 10, 20, 40, 80]) {
      const { name, file } = await edited();
      const sent = sendSave(core(), file, 1).catch(() => undefined);
      await new Promise((resolve) => setTimeout(resolve, wait));
      await core().kill();
      await sent;
      await core().startAgain();
      await endsWell(core(), name, file, `after ${wait} ms`);
    }
  });

  /** The file is new, or it is old and the text is there to be saved. */
  async function endsWell(it: TestedCore, name: string, file: ChangedFileDto, when: string) {
    const kept = await until(
      async () => (await allChanges(it)).find(({ id }) => id === file.id),
      (found) => found?.saving === undefined,
    );
    if (kept === undefined) {
      expect(await onDisk(it, name), when).toBe(SAVED);
      return;
    }
    expect(await keptText(it, file.id), when).toBe(SAVED);
    const answer = await saveChanges(it, file, 1);
    // The worker of the killed core may have written the file in between: this job then changes nothing.
    if (answer.type === "job") await stopped(it, answer.job.id);
    expect(await onDisk(it, name), when).toBe(SAVED);
  }

  it.each(["written", "replaced", "removed"] as const)(
    "by somebody else, who had the file %s before its rename, leaves both texts",
    async (how) => {
      const { name, file } = await edited();
      const path = join(core().media, name);
      const change = {
        written: () => writeFile(path, "somebody else's"),
        replaced: async () => {
          await writeFile(`${path}.new`, "somebody else's");
          await rename(`${path}.new`, path);
        },
        removed: () => rm(path),
      }[how];
      await heldSave({ stopAt: name }, file);
      // Windows lets nobody write to the file or replace it while the save has it open.
      const waits = process.platform === "win32" && how !== "removed";
      if (waits) await expect(change()).rejects.toThrow();
      else await change();
      await kill("worker");
      // The file is free only once Windows has closed what the killed worker had open.
      if (waits) {
        await until(
          () =>
            change().then(
              () => true,
              () => false,
            ),
          (changed) => changed,
        );
      }
      expect((await settled(file)).original.step).toBe(0);
      expect(await keptText(core(), file.id)).toBe(TYPED);
      if (how === "removed") {
        succeeded(await stopped(core(), await saveByJob(core(), file, 2)));
        expect(await onDisk(core(), name)).toBe(TYPED);
        return;
      }
      const { details } = await refusal(await sendSave(core(), file, 2), 409, "CONFLICT");
      expect(details).toMatchObject({ reason: "changed" });
      expect(await onDisk(core(), name)).toBe("somebody else's");
    },
  );

  it("by a full or a failing disk of the file keeps the text", async () => {
    for (const error of ["ENOSPC", "EIO"]) {
      const { name, file } = await edited();
      await core().disk.setFaults({ disk: "refusing", dir: core().media, needs: "write", error });
      await stopped(core(), await saveByJob(core(), file, 1));
      const [kept] = [
        await until(
          () => allChanges(core()),
          (all) => all.every((it) => it.saving === undefined),
        ),
      ];
      expect(kept.map(({ id }) => id)).toContain(file.id);
      await core().disk.setFaults();
      expect(await onDisk(core(), name)).toBe(OLD);
      expect(await keptText(core(), file.id)).toBe(SAVED);
      succeeded(await stopped(core(), await saveByJob(core(), file, 1)));
      expect(await onDisk(core(), name)).toBe(SAVED);
    }
  });
});
