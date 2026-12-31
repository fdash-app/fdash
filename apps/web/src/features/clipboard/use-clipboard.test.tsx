// @vitest-environment happy-dom
import type { CoreClient } from "@fdash-app/web-core";
import { act, cleanup } from "@testing-library/react";
import { afterEach, describe, expect, it, vi } from "vitest";
import { renderHookWithApp } from "../../test-support/render.tsx";
import { type ClipboardEvents, useClipboard } from "./use-clipboard.ts";

afterEach(cleanup);

const a = { rootId: "work", segments: ["src", "a.txt"] };
const dst = { rootId: "work", segments: ["dst"] };
const draftJob = (id: string) => ({
  id,
  kind: "plan",
  status: "draft",
  label: { kind: "copy", items: { names: ["a.txt"], count: 1 } },
  progress: { phase: "draft", bytesDone: 0, itemsDone: 0 },
  createdAt: 1,
  attempt: 1,
  draft: { kind: "transfer" as const, mode: "copy", sources: [a] },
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
  it("creates drafts, pastes asking about existing names, starts a waiting job and discards a job", async () => {
    const client = {
      createDraft: vi.fn(async () => ({ ok: true as const, value: draftJob("d1") })),
      pasteDraft: vi.fn(async () => ({
        ok: true as const,
        value: { ...draftJob("p1"), label: { kind: "text", text: "Copy a.txt" } },
      })),
      startDraft: vi.fn(async () => ({
        ok: true as const,
        value: { ...draftJob("u1"), status: "queued", label: { kind: "text", text: "Unpack a.zip" } },
      })),
      discardJob: vi.fn(async () => ({ ok: true as const, value: null })),
    } as unknown as Partial<CoreClient>;
    const log = events();
    const { result } = renderHookWithApp(() => useClipboard(log), client);
    await act(() => result.current.createDraft("copy", [a]));
    await act(() => result.current.pasteDraft("d1", dst));
    await act(() => result.current.startDraft("u1", dst));
    await act(() => result.current.clearDraft("d1"));
    expect(client.startDraft).toHaveBeenCalledWith({ params: { id: "u1" }, body: { targetDir: dst } });
    expect(client.createDraft).toHaveBeenCalledWith({ body: { kind: "copy", sources: [a] } });
    expect(client.pasteDraft).toHaveBeenCalledWith({
      params: { id: "d1" },
      body: { targetDir: dst, conflictPolicy: "ask" },
    });
    expect(client.discardJob).toHaveBeenCalledWith({ params: { id: "d1" } });
    expect(log.log).toEqual(["stored copy 1", "pasted Copy a.txt", "pasted Unpack a.zip"]);
  });

  it("reports a failure instead of storing", async () => {
    const client = {
      createDraft: vi.fn(async () => ({
        ok: false as const,
        error: { kind: "api" as const, code: "NOT_FOUND", message: "gone" },
      })),
    } as unknown as Partial<CoreClient>;
    const log = events();
    const { result } = renderHookWithApp(() => useClipboard(log), client);
    await act(() => result.current.createDraft("cut", [a]));
    expect(log.log).toEqual(["failed api"]);
  });
});
