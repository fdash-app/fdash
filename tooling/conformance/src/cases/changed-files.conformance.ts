import { chmod, link, rename, rm, stat, utimes, writeFile } from "node:fs/promises";
import { join } from "node:path";
import { type ChangedFileDto, ChangedFileSchema } from "@fdash-app/contracts";
import { describe, expect, it } from "vitest";
import {
  ASKING_EDITOR,
  addEditors,
  addSteps,
  ageChanges,
  allChanges,
  answerOf,
  changesOf,
  firstSteps,
  keepChanges,
  keptText,
  onDisk,
  saveByJob,
  saveChanges,
  sendSave,
  sendSteps,
  sha256,
  step,
} from "../harness/changed-files.ts";
import { useTestedCore } from "../harness/core.ts";
import { EventClient } from "../harness/events.ts";
import { change, refusal, stopped, submit, succeeded } from "../harness/requests.ts";
import { until } from "../harness/until.ts";

/** What fdash keeps of a file that is changed in an editor (ADR-0061): nothing typed is lost, no foreign change written over. */
describe("a changed file", { timeout: 60_000 }, () => {
  const core = useTestedCore({ plugins: true, prepare: addEditors });
  let count = 0;

  /** A file with the text `abc` and an editor that made it `abcd`. */
  async function edited(): Promise<{ readonly name: string; readonly file: ChangedFileDto }> {
    count += 1;
    const name = `file${count}.txt`;
    await writeFile(join(core().media, name), "abc");
    return { name, file: await keepChanges(core(), name, "abc", [step(1, 3, 0, "d")]) };
  }
  const conflict = async (response: Response, reason: string) => {
    const { details } = await refusal(response, 409, "CONFLICT");
    expect(details).toMatchObject({ reason });
    return details;
  };
  const isGone = async (response: Response) => refusal(response, 404, "NOT_FOUND");
  /** The end of a save as every view hears it. */
  const ended = (events: EventClient, file: ChangedFileDto, id?: string) =>
    events.next(
      "changedFile.changed",
      ({ payload }) =>
        payload.file.id === file.id &&
        (payload.savedUpTo !== undefined ||
          (payload.notSaved !== undefined && payload.notSaved.id === (id ?? payload.notSaved.id))),
    );

  it("is kept with its steps and saved by a job", async () => {
    const events = await EventClient.welcomed(core());
    const { name, file } = await edited();
    expect(file).toMatchObject({
      lastStep: 1,
      size: 4,
      original: { sha256: sha256("abc"), size: 3, step: 0 },
    });
    expect(await addSteps(core(), file, step(2, 0, 1, "A"), step(3, 4, 0, "ě"))).toBe(3);
    expect(await keptText(core(), file.id)).toBe("Abcdě");
    expect(await allChanges(core())).toContainEqual((await changesOf(core(), file.id)).file);
    expect(await onDisk(core(), name)).toBe("abc");

    const job = await stopped(core(), await saveByJob(core(), file, 3));
    succeeded(job);
    expect(job.label).toMatchObject({ kind: "plugin", pluginId: "editor" });
    expect(await onDisk(core(), name)).toBe("Abcdě");
    expect((await ended(events, file)).payload).toMatchObject({ savedUpTo: 3, ended: "saved" });
    await isGone(await core().request(`/changed-files/${file.id}`));
    await isGone(await core().request(`/changed-files/${file.id}/original`));
    // The view goes on: what it types next begins from what it saved.
    const next = await keepChanges(core(), name, "Abcdě", [step(4, 0, 0, "_")]);
    expect(next.original.step).toBe(3);
    expect(await keptText(core(), next.id)).toBe("_Abcdě");
    events.close();
  });

  it("takes a batch once however often it is sent, and none with a gap", async () => {
    const { file } = await edited();
    const batch = [step(2, 4, 0, "e"), step(3, 5, 0, "f")];
    expect(await addSteps(core(), file, ...batch)).toBe(3);
    expect(await addSteps(core(), file, ...batch, step(4, 6, 0, "g"))).toBe(4);
    const missing = await conflict(await sendSteps(core(), file, [step(6, 7, 0, "i")]), "stepMissing");
    expect(missing).toMatchObject({ lastStep: 4 });
    await conflict(await sendSteps(core(), file, [step(4, 6, 0, "G"), step(5, 7, 0, "h")]), "stepDiffers");
    expect(await keptText(core(), file.id)).toBe("abcdefg");
  });

  it("takes the same batch from two connections at the same time once", async () => {
    const { file } = await edited();
    const batch = Array.from({ length: 50 }, (_, index) => step(index + 2, 4 + index, 0, "x"));
    const answers = await Promise.all([1, 2, 3, 4].map(() => sendSteps(core(), file, batch)));
    expect(answers.map(({ status }) => status)).toEqual([200, 200, 200, 200]);
    expect(await keptText(core(), file.id)).toBe(`abcd${"x".repeat(50)}`);
  });

  it("answers the first steps that are sent again with what is kept", async () => {
    const { name, file } = await edited();
    const again = await keepChanges(core(), name, "abc", [step(1, 3, 0, "d"), step(2, 4, 0, "e")]);
    expect([again.id, again.claim]).toEqual([file.id, file.claim]);
    expect(await keptText(core(), file.id)).toBe("abcde");
  });

  it("belongs to one view at a time", async () => {
    const { name, file } = await edited();
    const second = firstSteps(name, "abc", [step(1, 3, 0, "x")], { view: "second" });
    const known = await conflict(await change(core(), "POST", "/changed-files", second), "alreadyChanged");
    expect(known).toMatchObject({ id: file.id });
    const claimed = change(core(), "POST", `/changed-files/${file.id}/claim`, { view: "second" });
    const taken = await answerOf(claimed, ChangedFileSchema);
    expect(taken.claim.view).toBe("second");
    await conflict(await sendSteps(core(), file, [step(2, 4, 0, "e")]), "claimed");
    await conflict(await sendSave(core(), file, 1), "claimed");
    const old = `/changed-files/${file.id}?claim=${file.claim.id}`;
    await conflict(await change(core(), "DELETE", old), "claimed");
    expect(await addSteps(core(), taken, step(2, 4, 0, "f"))).toBe(2);
    expect(await keptText(core(), file.id)).toBe("abcdf");
  });

  it("is never written over what somebody else made of it", async () => {
    const { name, file } = await edited();
    const path = join(core().media, name);
    // As long as before, and with the time it had.
    const { atime, mtime } = await stat(path);
    await writeFile(path, "abX");
    await utimes(path, atime, mtime);
    const found = await conflict(await sendSave(core(), file, 1), "changed");
    expect(found).toMatchObject({ sha256: sha256("abX") });
    // Another file took its name.
    await writeFile(`${path}.new`, "abY");
    await rename(`${path}.new`, path);
    await conflict(await sendSave(core(), file, 1), "changed");
    expect(await onDisk(core(), name)).toBe("abY");
    expect(await keptText(core(), file.id)).toBe("abcd");
    // "Keep my text": the user saw the other file and chooses.
    const instead = await keepChanges(core(), name, "abY", [step(1, 0, 3, "abcd")], {
      replaces: { id: file.id, claim: file.claim.id },
    });
    await isGone(await core().request(`/changed-files/${file.id}`));
    succeeded(await stopped(core(), await saveByJob(core(), instead, 1)));
    expect(await onDisk(core(), name)).toBe("abcd");
  });

  it("is made again when it is gone, and has nothing to save when it is that text already", async () => {
    const gone = await edited();
    await rm(join(core().media, gone.name));
    succeeded(await stopped(core(), await saveByJob(core(), gone.file, 1)));
    expect(await onDisk(core(), gone.name)).toBe("abcd");
    const same = await edited();
    await writeFile(join(core().media, same.name), "abcd");
    expect(await saveChanges(core(), same.file, 1)).toEqual({ type: "saved" });
    await isGone(await core().request(`/changed-files/${same.file.id}`));
  });

  it("stays unsaved when it is read-only, although the job succeeds", async () => {
    const events = await EventClient.welcomed(core());
    const { name, file } = await edited();
    const path = join(core().media, name);
    await chmod(path, 0o444);
    const id = await saveByJob(core(), file, 1);
    succeeded(await stopped(core(), id));
    const { payload } = await ended(events, file, id);
    expect(payload).toMatchObject({ notSaved: { id, upTo: 1, reason: "readOnly" } });
    expect(await onDisk(core(), name)).toBe("abc");
    expect(await keptText(core(), file.id)).toBe("abcd");
    await chmod(path, 0o644);
    succeeded(await stopped(core(), await saveByJob(core(), file, 1)));
    expect(await onDisk(core(), name)).toBe("abcd");
    events.close();
  });

  it("with other names is previewed before it is separated from them", async () => {
    const { name, file } = await edited();
    await link(join(core().media, name), join(core().media, `${name}.other.txt`));
    const answer = await saveChanges(core(), file, 1);
    expect(answer.type).toBe("plan");
    expect(await onDisk(core(), name)).toBe("abc");
    expect(await keptText(core(), file.id)).toBe("abcd");
  });

  it("is previewed for a plugin that may not save directly, and saved once the user agrees", async () => {
    const events = await EventClient.welcomed(core());
    const { name, file } = await edited();
    const answer = await saveChanges(core(), file, 1, ASKING_EDITOR);
    if (answer.type !== "plan") throw new Error(`The save is a ${answer.type}`);
    expect(answer.plan.requiresConfirmation).toBe(true);
    expect((await changesOf(core(), file.id)).file.saving).toEqual({ id: answer.plan.id, upTo: 1 });
    expect(await onDisk(core(), name)).toBe("abc");
    await submit(core(), answer.plan.id);
    expect((await ended(events, file)).payload.ended).toBe("saved");
    expect(await onDisk(core(), name)).toBe("abcd");
    events.close();
  });

  it("keeps what is typed while it is saved", async () => {
    const events = await EventClient.welcomed(core());
    const { name, file } = await edited();
    const [id] = await Promise.all([
      saveByJob(core(), file, 1),
      sendSteps(core(), file, [step(2, 4, 0, "e")]),
    ]);
    succeeded(await stopped(core(), id));
    expect((await ended(events, file)).payload.savedUpTo).toBe(1);
    expect(await onDisk(core(), name)).toBe("abcd");
    expect(await keptText(core(), file.id)).toBe("abcde");
    succeeded(await stopped(core(), await saveByJob(core(), file, 2)));
    expect(await onDisk(core(), name)).toBe("abcde");
    events.close();
  });

  it("is refused above the limits, with a reason, and what is kept stays", async () => {
    const { file } = await edited();
    const refused = async (response: Response, reason: string) =>
      expect((await refusal(response, 400, "VALIDATION_ERROR")).details).toMatchObject({ reason });
    await refused(await sendSteps(core(), file, [step(2, 0, 0, "x".repeat(512 * 1024))]), "tooLarge");
    const large = "x".repeat(256 * 1024 + 1);
    await writeFile(join(core().media, "large.txt"), large);
    const first = firstSteps("large.txt", large, [step(1, 0, 0, "x")]);
    await refused(await change(core(), "POST", "/changed-files", first), "tooLarge");
    const half = "y".repeat(256 * 1024);
    let last = await addSteps(core(), file, step(2, 0, 4, half));
    let answer = await sendSteps(core(), file, [step(last + 1, 0, half.length, half)]);
    while (answer.status === 200) {
      last += 1;
      answer = await sendSteps(core(), file, [step(last + 1, 0, half.length, half)]);
    }
    await refused(answer, "tooManySteps");
    expect(await keptText(core(), file.id)).toBe(half);
  });

  it("is discarded by its view and from the list", async () => {
    const events = await EventClient.welcomed(core());
    for (const query of [(file: ChangedFileDto) => `?claim=${file.claim.id}`, () => ""]) {
      const { name, file } = await edited();
      const address = `/changed-files/${file.id}${query(file)}`;
      expect((await change(core(), "DELETE", address)).status).toBe(204);
      const isEnd = ({ payload }: { payload: { file: { id: string }; ended?: string | undefined } }) =>
        payload.file.id === file.id && payload.ended === "discarded";
      await events.next("changedFile.changed", isEnd);
      await isGone(await core().request(`/changed-files/${file.id}`));
      expect(await onDisk(core(), name)).toBe("abc");
    }
    events.close();
  });

  it("is refused outside the roots and for a plugin that reads no files", async () => {
    const { name } = await edited();
    const elsewhere = {
      ...firstSteps(name, "abc", [step(1, 3, 0, "d")]),
      path: { rootId: "x", segments: ["a"] },
    };
    expect((await change(core(), "POST", "/changed-files", elsewhere)).status).toBeGreaterThanOrEqual(400);
    const nobody = firstSteps(name, "abc", [step(1, 3, 0, "d")], { plugin: "nobody" });
    await refusal(await change(core(), "POST", "/changed-files", nobody), 404, "NOT_FOUND");
  });

  it("is in no line of the log and in no refusal", async () => {
    const { file } = await edited();
    const secret = "correct-horse-battery";
    const encoded = Buffer.from(secret).toString("base64");
    await addSteps(core(), file, step(2, 4, 0, secret));
    const wrong = [step(9, 0, 0, secret), { ...step(3, 0, 0, secret), at: -1 }, step(3, 99_999, 0, secret)];
    for (const each of wrong) {
      const said = await (await sendSteps(core(), file, [each])).text();
      expect(said).not.toContain(secret);
      expect(said).not.toContain(encoded);
    }
    const id = await saveByJob(core(), file, 2);
    succeeded(await stopped(core(), id));
    expect(core().log()).not.toContain(secret);
    expect(core().log()).not.toContain(encoded);
  });
});

describe("a changed file that nobody comes back to", { timeout: 60_000 }, () => {
  /** What runs every 10 minutes elsewhere, and first after them: long enough here for a client to come back. */
  const env = { FDASH_TEST_MAINTENANCE_SECONDS: "5" };
  const core = useTestedCore({ plugins: true, prepare: addEditors, env });

  async function kept(name: string): Promise<string> {
    await writeFile(join(core().media, name), "abc");
    return (await keepChanges(core(), name, "abc", [step(1, 3, 0, "d")])).id;
  }

  const untilLeft = (...ids: readonly string[]) =>
    until(
      async () => (await allChanges(core())).map(({ id }) => id),
      (left) => left.length === ids.length && ids.every((id) => left.includes(id)),
    );

  it("outlives a restart, stays for 30 days and goes after them, unless a client comes back to it first", async () => {
    const [shown, left] = [await kept("shown.txt"), await kept("left.txt")];
    await ageChanges(core(), 31, [left]);
    await ageChanges(core(), 29, [shown]);
    // The maintenance has run: what is one day younger stays.
    await untilLeft(shown);
    expect(await keptText(core(), shown)).toBe("abcd");
    const other = await kept("left.txt");
    await ageChanges(core(), 31);
    // Nothing goes with the start itself.
    const events = await EventClient.welcomed(core());
    events.send({ type: "changedFiles.inUse", ids: [shown] });
    expect((await allChanges(core())).map(({ id }) => id).sort()).toEqual([shown, other].sort());
    await untilLeft(shown);
    expect(await keptText(core(), shown)).toBe("abcd");
    events.close();
    await ageChanges(core(), 31);
    await untilLeft();
    expect(await onDisk(core(), "shown.txt")).toBe("abc");
  });
});
