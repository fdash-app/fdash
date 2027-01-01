// @vitest-environment happy-dom
import type { DesktopClipboardRead } from "@fdash-app/contracts";
import type { CoreClient } from "@fdash-app/web-core";
import { act, cleanup } from "@testing-library/react";
import { afterEach, describe, expect, it, vi } from "vitest";
import { renderHookWithApp } from "../../test-support/render.tsx";
import { useStartWaitingJob } from "../jobs/use-start-waiting-job.ts";
import type { ClipboardEvents } from "./clipboard-events.ts";
import { useClipboard } from "./use-clipboard.ts";

afterEach(cleanup);

const a = { rootId: "work", segments: ["src", "a.txt"] };
const dst = { rootId: "work", segments: ["dst"] };
const draftJob = (id: string) => ({
  id,
  kind: "plan" as const,
  status: "draft" as const,
  label: { kind: "copy" as const, items: { names: ["a.txt"], count: 1 } },
  progress: { phase: "working" as const, bytesDone: 0, itemsDone: 0 },
  createdAt: 1,
  attempt: 1,
  draft: { kind: "transfer" as const, mode: "copy" as const, sources: [a] },
});

function events(): ClipboardEvents & { readonly log: string[] } {
  const log: string[] = [];
  return {
    log,
    onStored: (mode, count, onlyHere = 0) => void log.push(`stored ${mode} ${count} ${onlyHere}`),
    onUnavailable: (problem) => void log.push(`unavailable ${problem}`),
    onNothingToPaste: (reason) => void log.push(`nothing ${reason}`),
    onNotItems: (counts) => void log.push(`not items ${counts.outside} ${counts.gone}`),
    onPasted: (label) => void log.push(`pasted ${label.kind === "text" ? label.text : label.kind}`),
    onFailed: (error) => void log.push(`failed ${error.kind}`),
  };
}

describe("useClipboard", () => {
  it("creates a draft, pastes it asking about existing names and clears it", async () => {
    const client = {
      createDraft: vi.fn(async () => ({ ok: true as const, value: draftJob("d1") })),
      pasteDraft: vi.fn(async () => ({
        ok: true as const,
        value: { ...draftJob("p1"), label: { kind: "text", text: "Copy a.txt" } },
      })),
      discardJob: vi.fn(async () => ({ ok: true as const, value: null })),
    } as unknown as Partial<CoreClient>;
    const log = events();
    const jobs = [draftJob("d1")];
    const { result } = renderHookWithApp(() => useClipboard(log, jobs, {}), client);
    await act(async () => result.current.copy([a]));
    await act(async () => result.current.paste(dst));
    await act(async () => result.current.clear());
    expect(client.createDraft).toHaveBeenCalledWith({ body: { kind: "copy", sources: [a] } });
    expect(client.pasteDraft).toHaveBeenCalledWith({
      params: { id: "d1" },
      body: { targetDir: dst, conflictPolicy: "ask" },
    });
    expect(client.discardJob).toHaveBeenCalledWith({ params: { id: "d1" } });
    expect(log.log).toEqual(["stored copy 1 0", "pasted Copy a.txt"]);
  });

  it("reports a failure instead of storing", async () => {
    const client = {
      createDraft: vi.fn(async () => ({
        ok: false as const,
        error: { kind: "api" as const, code: "NOT_FOUND", message: "gone" },
      })),
    } as unknown as Partial<CoreClient>;
    const log = events();
    const { result } = renderHookWithApp(() => useClipboard(log, [], {}), client);
    await act(async () => result.current.cut([a]));
    expect(log.log).toEqual(["failed api"]);
  });

  it("starts a waiting job into the folder", async () => {
    const client = {
      startDraft: vi.fn(async () => ({
        ok: true as const,
        value: { ...draftJob("u1"), status: "queued", label: { kind: "text", text: "Unpack a.zip" } },
      })),
    } as unknown as Partial<CoreClient>;
    const log = events();
    const { result } = renderHookWithApp(() => useStartWaitingJob(log), client);
    await act(() => result.current("u1", dst));
    expect(client.startDraft).toHaveBeenCalledWith({ params: { id: "u1" }, body: { targetDir: dst } });
    expect(log.log).toEqual(["pasted Unpack a.zip"]);
  });
});

describe("useClipboard with the computer's clipboard", () => {
  const files = (read: DesktopClipboardRead) => ({
    write: vi.fn(async () => ({ type: "written" as const, onlyHere: 1 })),
    read: vi.fn(async () => read),
    pasted: vi.fn(async () => undefined),
  });
  const cut = { type: "files" as const, mode: "cut" as const, sources: [a], token: 7 };
  const job = { ...draftJob("t1"), status: "queued", label: { kind: "text", text: "Move a.txt" } };
  const planned = {
    transferPlan: vi.fn(async () => ({ ok: true as const, value: { id: "p1" } })),
    discardPlan: vi.fn(async () => ({ ok: true as const, value: null })),
  };

  const used = async (read: DesktopClipboardRead, submit: CoreClient["submitJob"]) => {
    const client = { ...planned, submitJob: submit } as unknown as Partial<CoreClient>;
    const clipboardFiles = files(read);
    const log = events();
    const { result } = renderHookWithApp(() => useClipboard(log, [], { clipboardFiles }), client);
    await act(async () => result.current.paste(dst));
    return { log: log.log, clipboardFiles, result };
  };

  it("copies without a draft and says what only fdash can paste", async () => {
    const clipboardFiles = files(cut);
    const log = events();
    const { result } = renderHookWithApp(() => useClipboard(log, [], { clipboardFiles }), {});
    await act(async () => result.current.copy([a]));
    expect(clipboardFiles.write).toHaveBeenCalledWith("copy", [a]);
    expect(log.log).toEqual(["stored copy 1 1"]);
  });

  it("pastes a cut as a move job and uses it up once the job is taken", async () => {
    const submit = vi.fn(async () => ({ ok: true as const, value: job }));
    const { log, clipboardFiles } = await used(cut, submit as unknown as CoreClient["submitJob"]);
    expect(planned.transferPlan).toHaveBeenLastCalledWith({
      body: {
        kind: "move",
        sources: [a],
        targetDir: dst,
        conflictPolicy: "ask",
        copyIntoOwnFolder: "makeCopy",
      },
    });
    expect(clipboardFiles.pasted).toHaveBeenCalledWith(7, true);
    expect(log).toEqual(["pasted Move a.txt"]);
  });

  it("asks for a copy beside the source when a copy is pasted into its own folder", async () => {
    const submit = vi.fn(async () => ({ ok: true as const, value: job }));
    await used({ ...cut, mode: "copy" }, submit as unknown as CoreClient["submitJob"]);
    expect(planned.transferPlan).toHaveBeenLastCalledWith({
      body: expect.objectContaining({ kind: "copy", copyIntoOwnFolder: "makeCopy" }) as unknown,
    });
  });

  it("keeps a cut that the core did not take", async () => {
    const submit = vi.fn(async () => ({ ok: false as const, error: { kind: "network", message: "off" } }));
    const { log, clipboardFiles } = await used(cut, submit as unknown as CoreClient["submitJob"]);
    expect(clipboardFiles.pasted).toHaveBeenCalledWith(7, false);
    expect(log).toEqual(["failed network"]);
  });

  it.each([
    [{ type: "nothing", reason: "empty" }, "nothing empty"],
    [{ type: "problem", reason: "busy" }, "unavailable busy"],
    [{ type: "notItems", outside: 2, gone: 1, denied: 0, unsupported: 0, failed: 0 }, "not items 2 1"],
  ] as const)("makes no job of %o", async (read, said) => {
    const submit = vi.fn();
    const { log, clipboardFiles } = await used(read, submit);
    expect(submit).not.toHaveBeenCalled();
    expect(clipboardFiles.pasted).not.toHaveBeenCalled();
    expect(log).toEqual([said]);
  });
});
