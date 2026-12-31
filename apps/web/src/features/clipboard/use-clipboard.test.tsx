// @vitest-environment happy-dom
import type { CoreClient } from "@fdash-app/web-core";
import { act, cleanup } from "@testing-library/react";
import { afterEach, describe, expect, it, vi } from "vitest";
import { renderHookWithApp } from "../../test-support/render.tsx";
import { useStartWaitingJob } from "../jobs/use-start-waiting-job.ts";
import { type ClipboardEvents, useClipboard } from "./use-clipboard.ts";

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
    onStored: (mode, count) => void log.push(`stored ${mode} ${count}`),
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
    const { result } = renderHookWithApp(() => useClipboard(log, jobs), client);
    await act(async () => result.current.copy([a]));
    await act(async () => result.current.paste(dst));
    await act(async () => result.current.clear());
    expect(client.createDraft).toHaveBeenCalledWith({ body: { kind: "copy", sources: [a] } });
    expect(client.pasteDraft).toHaveBeenCalledWith({
      params: { id: "d1" },
      body: { targetDir: dst, conflictPolicy: "ask" },
    });
    expect(client.discardJob).toHaveBeenCalledWith({ params: { id: "d1" } });
    expect(log.log).toEqual(["stored copy 1", "pasted Copy a.txt"]);
  });

  it("reports a failure instead of storing", async () => {
    const client = {
      createDraft: vi.fn(async () => ({
        ok: false as const,
        error: { kind: "api" as const, code: "NOT_FOUND", message: "gone" },
      })),
    } as unknown as Partial<CoreClient>;
    const log = events();
    const { result } = renderHookWithApp(() => useClipboard(log, []), client);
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
