import type { JobDto, VfsPathDto } from "@fdash-app/contracts";
import { describe, expect, it } from "vitest";
import type { Row } from "../listing/listing-view.ts";
import { type ShownTab, type ShownWait, shownStep } from "./shown-entry.ts";

const folder: VfsPathDto = { rootId: "media", segments: ["docs"] };
const shows: VfsPathDto = { rootId: "media", segments: ["docs", "new.txt"] };
const wait: ShownWait = { jobId: "1", panel: 0, tabId: "t", cursor: "old.txt" };
const row = (name: string) => ({ name }) as Row;
const tab: ShownTab = { location: folder, cursor: "old.txt", rows: [row("new.txt"), row("old.txt")] };
const job = (over: Partial<JobDto> = {}) =>
  ({ id: "1", status: "succeeded", plan: { shows }, ...over }) as unknown as JobDto;

describe("the entry to show after a job", () => {
  it("is shown once the job succeeded and the list has it, also when the job skipped its step", () => {
    expect(shownStep(wait, job(), tab)).toEqual({ kind: "show", name: "new.txt" });
    expect(shownStep(wait, job({ result: { itemsSkipped: 1 } }), tab)).toMatchObject({ kind: "show" });
  });

  it("is waited for while the job runs, the listing lacks it or another tab is shown", () => {
    const still = { kind: "wait", wait };
    expect(shownStep(wait, undefined, tab)).toEqual(still);
    expect(shownStep(wait, job({ status: "running" }), tab)).toEqual(still);
    expect(shownStep(wait, job(), { ...tab, rows: [row("old.txt")] })).toEqual(still);
    expect(shownStep(wait, job(), { ...tab, rows: null })).toEqual(still);
  });

  it("is left alone once the user moved, went elsewhere or closed the tab, or the job did not succeed", () => {
    const drop = { kind: "drop" };
    expect(shownStep(wait, job({ status: "running" }), { ...tab, cursor: "new.txt" })).toEqual(drop);
    expect(shownStep(wait, job(), { ...tab, location: { rootId: "media", segments: [] } })).toEqual(drop);
    expect(shownStep(wait, job(), undefined)).toEqual(drop);
    expect(shownStep(wait, job({ status: "failed" }), tab)).toEqual(drop);
    expect(shownStep(wait, job({ plan: undefined }), tab)).toEqual(drop);
  });

  it("follows the job of a task's plan that runs without the preview", () => {
    const task = job({ plan: undefined, result: { startedPlanId: "1-plan" } });
    expect(shownStep(wait, task, tab)).toEqual({ kind: "wait", wait: { ...wait, jobId: "1-plan" } });
  });
});
