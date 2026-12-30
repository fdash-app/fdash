import { describe, expect, it, vi } from "vitest";
import type { ItemAnswer } from "../core/running-core.ts";
import { openItem } from "./open-item.ts";

const path = { rootId: "media", segments: ["a.txt"] };
const located = (kind: "file" | "folder" = "file"): ItemAnswer => ({
  type: "item.located",
  id: 1,
  osPath: "/media/a.txt",
  kind,
  mayRun: false,
});

function setup(answer: ItemAnswer | undefined) {
  const system = {
    open: vi.fn(async () => undefined),
    reveal: vi.fn(async () => undefined),
  };
  const locate = vi.fn(async () => answer);
  return { system, locate, deps: { system, locate } };
}

describe("openItem", () => {
  it("opens or shows what the core located", async () => {
    const { deps, system } = setup(located());
    expect(await openItem(deps, { path, how: "open" })).toEqual({ ok: true });
    expect(await openItem(deps, { path, how: "reveal" })).toEqual({ ok: true });
    expect([system.open, system.reveal].map(({ mock }) => mock.calls.length)).toEqual([1, 1]);
  });

  it.each([
    { path: "/etc/passwd", how: "open" },
    { osPath: "/etc/passwd", how: "open" },
    { path, how: "start" },
    { path, how: "open", osPath: "/etc/passwd" },
    { path: { rootId: "media", segments: [".."], mayRun: true }, how: "open" },
    null,
  ])("asks nothing for a message of another shape: %j", async (message) => {
    const { deps, system, locate } = setup(located());
    expect(await openItem(deps, message)).toEqual({ ok: false, error: "refused" });
    expect(locate).not.toHaveBeenCalled();
    expect(system.open).not.toHaveBeenCalled();
  });

  it.each([
    ["gone", "gone"],
    ["denied", "denied"],
    ["unsupported", "unsupported"],
    ["failed", "refused"],
  ] as const)("says why the core refused: %s", async (reason, error) => {
    const { deps, system } = setup({ type: "item.refused", id: 1, reason });
    expect(await openItem(deps, { path, how: "open" })).toEqual({ ok: false, error });
    expect(system.open).not.toHaveBeenCalled();
  });

  it("opens no folder, shows one, and says so when no core answers", async () => {
    const folder = setup(located("folder"));
    expect(await openItem(folder.deps, { path, how: "open" })).toEqual({ ok: false, error: "unsupported" });
    expect(await openItem(folder.deps, { path, how: "reveal" })).toEqual({ ok: true });
    expect(folder.system.open).not.toHaveBeenCalled();
    const gone = setup(undefined);
    expect(await openItem(gone.deps, { path, how: "open" })).toEqual({ ok: false, error: "refused" });
  });
});
