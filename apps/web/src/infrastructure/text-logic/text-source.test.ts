import { routes } from "@fdash-app/contracts";
import { afterEach, expect, it, vi } from "vitest";
import { screenRights, TextSource } from "./text-source.ts";

afterEach(() => {
  vi.unstubAllGlobals();
  vi.restoreAllMocks();
});

it("waits only so long for a part of a file and for its encoding, and as long as it takes for a scan", async () => {
  const late = vi.spyOn(AbortSignal, "timeout").mockReturnValue(AbortSignal.abort(new Error("too late")));
  // A disk that hangs: only the signal ends it.
  const fetch = vi.fn((_: string, { signal }: { readonly signal: AbortSignal }) =>
    signal.aborted ? Promise.reject(signal.reason as Error) : Promise.resolve(new Response("")),
  );
  vi.stubGlobal("fetch", fetch);
  const tell = vi.fn();
  const rights = screenRights("notes", { rootId: "media", segments: ["a.log"] });
  const source = new TextSource({
    client: { streamUrl: (path) => path },
    rights,
    tell,
    take: () => undefined,
  });
  const ask = { ask: "read", query: {}, range: null } as const;
  await source.read({ ...ask, id: 1, path: routes.fileEncoding.path });
  await source.read({ ...ask, id: 2, path: routes.content.path, range: "bytes=0-9" });
  expect(tell.mock.calls).toEqual([1, 2].map((id) => [{ tell: "notAnswered", id, message: "too late" }]));
  late.mockClear();
  await source.read({ ...ask, id: 3, path: routes.textMatches.path });
  expect(late).not.toHaveBeenCalled();
  expect(tell).toHaveBeenLastCalledWith({ tell: "answered", id: 3 });
});

it("asks for a screen at the addresses that take a plugin instead of a token", () => {
  const rights = screenRights("notes", { rootId: "media", segments: ["a.log"] });
  const query = { token: "screen", encoding: "utf-8" };
  const asked = { encoding: "utf-8", path: "/media/a.log", plugin: "notes" };
  for (const [scan, file] of [
    [routes.textLines, routes.fileLines],
    [routes.textMatches, routes.fileMatches],
    [routes.content, routes.content],
  ] as const)
    expect(rights.asked({ path: scan.path, query })).toEqual({ path: file.path, query: asked });
});
