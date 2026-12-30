import { readFile, writeFile } from "node:fs/promises";
import { join } from "node:path";
import { ChangedFileSchema } from "@fdash-app/contracts";
import { describe, expect, it } from "vitest";
import {
  addEditors,
  addSteps,
  answerOf,
  changesOf,
  firstSteps,
  keptBytes,
  onDisk,
  saveByJob,
  sha256,
  step,
} from "../harness/changed-files.ts";
import { useTestedCore } from "../harness/core.ts";
import { change, stopped, succeeded } from "../harness/requests.ts";
import { until } from "../harness/until.ts";

/** A step names the encoding when it changes it, as "Change to UTF-8" does (ADR-0061). */
describe("the encoding of a changed file", () => {
  const core = useTestedCore({ plugins: true, prepare: addEditors });

  it("comes back after a reload and an undo of its change, also over a save", async () => {
    const [old, typed] = [Buffer.from("70f8", "hex"), Buffer.from("70f869", "hex")];
    const to = (number: number, went: number, came: Buffer, encoding: "utf-8" | "windows-1250") => ({
      ...step(number, 1, went, ""),
      ...{ came: came.toString("base64"), encoding },
    });
    const toUtf8 = to(2, 1, Buffer.from("ř"), "utf-8");
    const back = { ...to(3, 2, Buffer.from("f8", "hex"), "windows-1250"), kind: "undo", group: 2 } as const;
    for (const saves of [false, true]) {
      const name = `${saves ? "saved" : "kept"}.txt`;
      await writeFile(join(core().media, name), old);
      const first = {
        ...firstSteps(name, "", [step(1, 2, 0, "i"), toUtf8]),
        ...{ original: sha256(old), encoding: "windows-1250" },
      };
      const file = await answerOf(change(core(), "POST", "/changed-files", first), ChangedFileSchema);
      // One more step, so that the save leaves the record.
      expect(await addSteps(core(), file, back)).toBe(3);
      if (saves) {
        succeeded(await stopped(core(), await saveByJob(core(), file, 2)));
        expect(await onDisk(core(), name)).toBe("při");
        await until(
          () => changesOf(core(), file.id),
          (kept) => kept.file.original.step === 2,
        );
      }
      const kept = await changesOf(core(), file.id);
      expect(kept.file.encoding).toBe(saves ? "utf-8" : "windows-1250");
      expect(kept.steps.map(({ encoding }) => encoding)).toEqual(
        saves ? ["windows-1250"] : [undefined, "utf-8", "windows-1250"],
      );
      expect(await keptBytes(core(), file.id)).toEqual(typed);
    }
  });

  it("is not needed: bytes that are no text are kept, read, saved and taken back", async () => {
    const [name, old, changed] = [
      "bytes.bin",
      Buffer.from("00ff0080", "hex"),
      Buffer.from("0000fe0080", "hex"),
    ];
    await writeFile(join(core().media, name), old);
    const of = (number: number, went: number, came: string) => ({
      ...{ ...step(number, 1, went, ""), group: 1 },
      came: Buffer.from(came, "hex").toString("base64"),
    });
    const { encoding: _, ...first } = firstSteps(name, "", [of(1, 1, "00fe")]);
    const keep = () =>
      answerOf(
        change(core(), "POST", "/changed-files", { ...first, original: sha256(old) }),
        ChangedFileSchema,
      );
    const file = await keep();
    expect(file).not.toHaveProperty("encoding");
    expect((await keep()).id).toBe(file.id);
    expect(await keptBytes(core(), file.id)).toEqual(changed);

    expect(await addSteps(core(), file, { ...of(2, 2, "ff"), kind: "undo" })).toBe(2);
    expect(await keptBytes(core(), file.id)).toEqual(old);
    succeeded(await stopped(core(), await saveByJob(core(), file, 1)));
    expect(await readFile(join(core().media, name))).toEqual(changed);
    const kept = await until(
      () => changesOf(core(), file.id),
      ({ file: now }) => now.original.step === 1,
    );
    expect(kept.file).not.toHaveProperty("encoding");
    expect(await keptBytes(core(), file.id)).toEqual(old);
    succeeded(await stopped(core(), await saveByJob(core(), file, 2)));
    expect(await readFile(join(core().media, name))).toEqual(old);
  });
});
