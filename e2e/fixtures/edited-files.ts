import { createHash } from "node:crypto";
import { existsSync, mkdirSync, readFileSync, renameSync, rmSync, writeFileSync } from "node:fs";
import { join } from "node:path";
import { type APIRequestContext, expect } from "@playwright/test";
import { WORK_ROOT } from "./run-folders.ts";

/** A file of `/work/lines` that the plugin `sample-editor` edits */
const place = (name: string) => join(WORK_ROOT, "lines", name);

export function writeEdited(name: string, content: string | Uint8Array): void {
  mkdirSync(join(WORK_ROOT, "lines"), { recursive: true });
  // At once, as programs do that save well.
  const partial = place(`${name}.partial`);
  writeFileSync(partial, content);
  renameSync(partial, place(name));
}

export const deleteEdited = (name: string): void => rmSync(place(name));

/** `undefined` while it is not there. */
export function readEdited(name: string): string | undefined {
  const file = place(name);
  return existsSync(file) ? readFileSync(file, "utf8") : undefined;
}
export const readEditedBytes = (name: string): Buffer => readFileSync(place(name));

interface Kept {
  readonly items: readonly { readonly id: string; readonly claim: { readonly id: string } }[];
}
interface Steps {
  readonly steps: readonly { readonly at: number; readonly went: number; readonly came: string }[];
}

const keptFiles = async (request: APIRequestContext): Promise<Kept["items"]> =>
  ((await (await request.get("/api/v1/changed-files")).json()) as Kept).items;

/** The text of the one file with changes that the core keeps, saved or not; `undefined` while it keeps none. */
async function keptText(request: APIRequestContext): Promise<string | undefined> {
  const [file, second] = await keptFiles(request);
  if (file === undefined || second !== undefined) return undefined;
  const address = `/api/v1/changed-files/${file.id}`;
  const [original, content] = await Promise.all([request.get(`${address}/original`), request.get(address)]);
  // It may be saved between two requests.
  if (original.status() !== 200 || content.status() !== 200) return undefined;
  let text = await original.body();
  for (const { at, went, came } of ((await content.json()) as Steps).steps)
    text = Buffer.concat([text.subarray(0, at), Buffer.from(came, "base64"), text.subarray(at + went)]);
  return text.toString("utf8");
}

/** The core keeps this text, which is not in the file yet. */
export const expectKept = (request: APIRequestContext, text: string): Promise<void> =>
  expect.poll(() => keptText(request)).toBe(text);

export const expectNothingKept = (request: APIRequestContext): Promise<void> =>
  expect.poll(async () => (await keptFiles(request)).length).toBe(0);

/** Discards all unsaved changes, whoever has them. */
export async function discardChanges(request: APIRequestContext): Promise<void> {
  for (const { id } of await keptFiles(request))
    await request.delete(`/api/v1/changed-files/${id}`, { headers: { "x-fdash": "1" } });
}

/** Keeps letters that somebody typed at the start of a file at another time. */
export async function keepTyped(
  request: APIRequestContext,
  path: { readonly rootId: string; readonly segments: readonly string[] },
  content: string,
  letters: string,
): Promise<void> {
  const came = Buffer.from(letters).toString("base64");
  const response = await request.post("/api/v1/changed-files", {
    headers: { "x-fdash": "1" },
    data: {
      path,
      plugin: "text-editor",
      view: "at-another-time",
      original: createHash("sha256").update(content).digest("hex"),
      encoding: "utf-8",
      steps: [{ number: 1, at: 0, went: 0, came, kind: "typed", group: 1 }],
    },
  });
  expect(response.ok(), await response.text()).toBe(true);
}
