import { createHash } from "node:crypto";
import { mkdir, readFile, writeFile } from "node:fs/promises";
import { join } from "node:path";
import { DatabaseSync } from "node:sqlite";
import {
  type ChangedFileContentDto,
  ChangedFileContentSchema,
  type ChangedFileDto,
  ChangedFileSchema,
  ChangedFilesSchema,
  type ChangedStepDto,
  ChangedStepsAddedSchema,
  type SaveChangedFileResponseDto,
  SaveChangedFileResponseSchema,
} from "@fdash-app/contracts";
import { expect } from "vitest";
import type { TestedCore } from "./core.ts";
import type { EventClient } from "./events.ts";
import { change, inMedia, refusal } from "./requests.ts";

/** The plugins of these cases: one that may save without the preview, and one that may not. */
const EDITOR = "editor";
export const ASKING_EDITOR = "asking-editor";

export async function addEditors({ plugins }: { readonly plugins: string }): Promise<void> {
  for (const id of [EDITOR, ASKING_EDITOR]) {
    const folder = join(plugins, id);
    await mkdir(join(folder, "ui"), { recursive: true });
    const manifest = {
      ...{ id, name: `Plugin ${id}`, version: "1.0.0", api: "^0.7.2" },
      permissions: { fs: "read", network: [], ...(id === EDITOR ? { changes: "direct" } : {}) },
      contributes: {
        viewers: [
          {
            ...{ id: `${id}.view`, title: "Edit", page: "ui/index.html" },
            extensions: [".txt"],
            mobile: true,
          },
        ],
      },
    };
    await writeFile(join(folder, "manifest.json"), JSON.stringify(manifest));
    await writeFile(join(folder, "ui/index.html"), "<!doctype html>");
  }
}

export const sha256 = (bytes: string | Buffer) => createHash("sha256").update(bytes).digest("hex");

/** The step `number` that puts `came` in the place of `went` bytes at `at`. */
export const step = (number: number, at: number, went: number, came: string): ChangedStepDto => ({
  ...{ number, at, went, kind: "typed", group: number },
  came: Buffer.from(came).toString("base64"),
});

/** What a page asks that opened the file `name` of the root `media` with the text `original`. */
export const firstSteps = (
  name: string,
  original: string,
  steps: readonly ChangedStepDto[],
  { view = "tab", plugin = EDITOR, ...rest }: Readonly<Record<string, unknown>> = {},
) => ({
  ...{ path: inMedia(name), plugin, view, original: sha256(original), encoding: "utf-8", steps },
  ...rest,
});

/** The answer of a request that must go well. */
export async function answerOf<T>(
  response: Promise<Response>,
  schema: { parse(value: unknown): T },
): Promise<T> {
  const answered = await response;
  const text = await answered.text();
  expect(answered.status, text).toBe(200);
  return schema.parse(JSON.parse(text));
}

export const keepChanges = (
  core: TestedCore,
  ...first: Parameters<typeof firstSteps>
): Promise<ChangedFileDto> =>
  answerOf(change(core, "POST", "/changed-files", firstSteps(...first)), ChangedFileSchema);

export const sendSteps = (core: TestedCore, file: ChangedFileDto, steps: readonly ChangedStepDto[]) =>
  change(core, "POST", `/changed-files/${file.id}/steps`, { claim: file.claim.id, steps });

export async function addSteps(
  core: TestedCore,
  file: ChangedFileDto,
  ...steps: readonly ChangedStepDto[]
): Promise<number> {
  return (await answerOf(sendSteps(core, file, steps), ChangedStepsAddedSchema)).lastStep;
}

export const sendSave = (
  core: TestedCore,
  file: ChangedFileDto,
  lastStep: number,
  plugin: string = EDITOR,
  more: { readonly sha256?: string } = {},
) =>
  change(core, "POST", `/changed-files/${file.id}/save`, {
    ...{ claim: file.claim.id, lastStep, plugin, directly: true, ...more },
  });

export const saveChanges = (...save: Parameters<typeof sendSave>): Promise<SaveChangedFileResponseDto> =>
  answerOf(sendSave(...save), SaveChangedFileResponseSchema);

/** Saves by a job and answers its id. */
export async function saveByJob(...save: Parameters<typeof sendSave>): Promise<string> {
  const answer = await saveChanges(...save);
  if (answer.type !== "job") throw new Error(`The save is a ${answer.type}`);
  return answer.job.id;
}

export const changesOf = (core: TestedCore, id: string): Promise<ChangedFileContentDto> =>
  answerOf(core.request(`/changed-files/${id}`), ChangedFileContentSchema);

export const allChanges = async (core: TestedCore): Promise<readonly ChangedFileDto[]> =>
  (await answerOf(core.request("/changed-files"), ChangedFilesSchema)).items;

/** The ids of those that a client shows. */
export const changesInUse = async (core: TestedCore): Promise<readonly string[]> =>
  (await answerOf(core.request("/changed-files"), ChangedFilesSchema)).inUse;

/** The text that a view gets that goes on with the file: the original with every step. */
export async function keptText(core: TestedCore, id: string): Promise<string> {
  return (await keptBytes(core, id)).toString("utf8");
}

export async function keptBytes(core: TestedCore, id: string): Promise<Buffer> {
  const { file, steps } = await changesOf(core, id);
  const response = await core.request(`/changed-files/${id}/original`);
  expect(response.status).toBe(200);
  let text = Buffer.from(await response.arrayBuffer());
  expect(response.headers.get("etag")).toBe(`"${file.original.sha256}"`);
  expect(sha256(text)).toBe(file.original.sha256);
  let last = file.original.step;
  for (const { number, at, went, came } of steps) {
    expect(number).toBe(last + 1);
    last = number;
    text = Buffer.concat([text.subarray(0, at), Buffer.from(came, "base64"), text.subarray(at + went)]);
  }
  expect([last, text.length]).toEqual([file.lastStep, file.size]);
  return text;
}

/** Makes kept files, all without `ids`, ones that nobody used for so many days. The core is down meanwhile. */
export async function ageChanges(core: TestedCore, days: number, ids?: readonly string[]): Promise<void> {
  await core.kill();
  const database = new DatabaseSync(join(core.config, "fdash.db"));
  try {
    const usedAt = Date.now() - days * 24 * 60 * 60 * 1_000;
    const age = database.prepare("UPDATE changed_files SET used_at = ? WHERE ? IS NULL OR id = ?");
    for (const id of ids ?? [null]) age.run(usedAt, id, id);
  } finally {
    database.close();
  }
  await core.startAgain();
}

export const onDisk = (core: TestedCore, name: string) => readFile(join(core.media, name), "utf8");

/** What the refusal of a conflict says of it. */
export const conflict = async (response: Response, reason: string) => {
  const { details } = await refusal(response, 409, "CONFLICT");
  expect(details).toMatchObject({ reason });
  return details;
};

/** The end of a save as every view hears it. */
export const ended = (events: EventClient, file: ChangedFileDto, id?: string) =>
  events.next(
    "changedFile.changed",
    ({ payload }) =>
      payload.file.id === file.id &&
      (payload.savedUpTo !== undefined ||
        (payload.notSaved !== undefined && payload.notSaved.id === (id ?? payload.notSaved.id))),
  );
