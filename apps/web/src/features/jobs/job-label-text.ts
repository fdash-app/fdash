import type { JobLabelDto } from "@fdash-app/contracts";
import { jobLabelLong, jobLabelShort, type PathStyle } from "@fdash-app/web-core";
import type { TFunction } from "i18next";

/**
 * A job's label in the user's words (web-core `job-label.ts` with the app's translations): the
 * short form a chip shows ("Copy · a.txt") and the long form that names the job to assistive
 * technology and in messages (`Copy "a.txt" to /work/dst`). `undo` (web-core `jobUndoKind`): the job takes the one
 * of the label back or does it again ("Undo: Copy · a.txt").
 */
export function jobLabelTexts(
  t: TFunction,
  paths: PathStyle,
  label: JobLabelDto,
  undo?: "undo" | "redo",
): { readonly short: string; readonly long: string } {
  const translate = (key: string, values?: Readonly<Record<string, string | number>>) =>
    t(key, { ...values });
  const named = (text: string) => (undo === undefined ? text : t(`jobLabel.${undo}`, { label: text }));
  return {
    short: named(jobLabelShort(label, translate)),
    long: named(jobLabelLong(label, translate, paths)),
  };
}

/** The long form alone: how messages and accessible names name a job. */
export function jobName(t: TFunction, paths: PathStyle, label: JobLabelDto, undo?: "undo" | "redo"): string {
  return jobLabelTexts(t, paths, label, undo).long;
}
