import { formatPathText, type JobDto, type UndoPreviewDto, UndoPreviewSchema } from "@fdash-app/contracts";
import { expect } from "vitest";
import type { TestedCore } from "./core.ts";
import { change, stopped, submit, succeeded } from "./requests.ts";

/** What the undo of a finished job would do. */
export async function previewUndo(core: TestedCore, id: string): Promise<UndoPreviewDto> {
  const response = await change(core, "POST", `/jobs/${id}/undo`);
  const text = await response.text();
  expect(response.status, text).toBe(200);
  return UndoPreviewSchema.parse(JSON.parse(text));
}

/** Starts the undo that a preview shows. */
export async function startUndo(core: TestedCore, { plan }: UndoPreviewDto): Promise<JobDto> {
  if (plan === undefined) throw new Error("Nothing goes back");
  return submit(core, plan.id);
}

/** Takes a finished job back and answers the job that did. */
export async function undo(core: TestedCore, id: string): Promise<JobDto> {
  const { id: started } = await startUndo(core, await previewUndo(core, id));
  const job = await stopped(core, started);
  succeeded(job);
  return job;
}

/** The things that stay, by path and reason. */
export const staysOf = ({ leftOut }: UndoPreviewDto): string[] =>
  leftOut.map(({ path, reason }) => `${formatPathText(path)}: ${reason}`);
