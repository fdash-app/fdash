import { writeFile } from "node:fs/promises";
import { join } from "node:path";
import type { ChangedFileDto } from "@fdash-app/contracts";
import { describe, expect, it } from "vitest";
import {
  ASKING_EDITOR,
  addEditors,
  addSteps,
  changesOf,
  conflict,
  ended,
  keepChanges,
  onDisk,
  saveChanges,
  sendSave,
  sha256,
  step,
} from "../harness/changed-files.ts";
import { useTestedCore } from "../harness/core.ts";
import { EventClient } from "../harness/events.ts";
import { change, refusal } from "../harness/requests.ts";

/** Only what a view has seen of a changed file is saved or discarded, and the view hears what became of it (ADR-0061). */
describe("what a view has seen of a changed file", { timeout: 60_000 }, () => {
  const core = useTestedCore({ plugins: true, prepare: addEditors });
  let count = 0;

  /** A file with the text `abc` and an editor that made it `abcd`. */
  async function edited(): Promise<{ readonly name: string; readonly file: ChangedFileDto }> {
    count += 1;
    const name = `seen${count}.txt`;
    await writeFile(join(core().media, name), "abc");
    return { name, file: await keepChanges(core(), name, "abc", [step(1, 3, 0, "d")]) };
  }
  it("tells its view when nobody confirms a save, before anybody asks, and can be saved again", async () => {
    const events = await EventClient.welcomed(core());
    const { file } = await edited();
    const answer = await saveChanges(core(), file, 1, ASKING_EDITOR);
    if (answer.type !== "plan") throw new Error(`The save is a ${answer.type}`);
    await change(core(), "DELETE", `/plans/${answer.plan.id}`);
    const { payload } = await ended(events, file, answer.plan.id);
    expect(payload.notSaved?.reason).toBe("cancelled");
    expect(payload.file.saving).toBeUndefined();
    expect((await saveChanges(core(), file, 1, ASKING_EDITOR)).type).toBe("plan");
    events.close();
  });

  it("is not written while the page shows another text than the one that is kept", async () => {
    const { name, file } = await edited();
    const shown = (text: string) => sendSave(core(), file, 1, undefined, { sha256: sha256(text) });
    await conflict(await shown("abcX"), "textDiffers");
    expect((await changesOf(core(), file.id)).file.saving).toBeUndefined();
    expect(await onDisk(core(), name)).toBe("abc");
    expect((await shown("abcd")).status).toBe(200);
  });

  it("is not discarded with steps that whoever discards it has not seen", async () => {
    const { file } = await edited();
    await addSteps(core(), file, step(2, 4, 0, "e"));
    const discard = (lastStep: string) =>
      change(core(), "DELETE", `/changed-files/${file.id}?claim=${file.claim.id}&lastStep=${lastStep}`);
    await refusal(await discard("1"), 409, "CONFLICT");
    await refusal(await discard("two"), 400, "VALIDATION_ERROR");
    expect((await discard("2")).status).toBe(204);
  });
});
