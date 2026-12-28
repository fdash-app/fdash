// @vitest-environment happy-dom
import type { PluginDto } from "@fdash-app/contracts";
import type { CoreClient } from "@fdash-app/web-core";
import { act, cleanup } from "@testing-library/react";
import { afterEach, describe, expect, it, vi } from "vitest";
import { TextLogic } from "../../infrastructure/text-logic/text-logic.ts";
import { fakePlatform } from "../../test-support/fake-platform.ts";
import { renderHookWithApp } from "../../test-support/render.tsx";
import { useViewersAhead } from "./use-viewers-ahead.ts";

afterEach(() => {
  cleanup();
  vi.restoreAllMocks();
});

const plugin = (id: string, status: PluginDto["status"], viewer: string, capabilities: string[]) =>
  ({
    id,
    name: id,
    version: "1.0.0",
    source: "builtin",
    status,
    permissions: { fs: "read", network: [] },
    commands: [],
    capabilities,
    viewers: [
      { id: viewer, title: id, page: "i.html", fileTypes: [], extensions: [], mimeTypes: [], mobile: true },
    ],
  }) as PluginDto;

/** Its screen has a text of any size. */
const [DECLARED] = plugin("logs", "enabled", "logs.text", []).viewers ?? [];
if (DECLARED === undefined) throw new Error("No viewer");
const { page: _, ...VIEWER } = DECLARED;
const TEXTS: PluginDto = {
  ...plugin("logs", "enabled", "logs.text", []),
  screens: [{ id: "logs.view", title: "Logs" }],
  viewers: [{ ...VIEWER, screen: "logs.view", reads: "text" }],
};

async function start(plugins: readonly PluginDto[], savesData = false) {
  const prepare = vi.spyOn(TextLogic, "prepare").mockReturnValue(undefined);
  const settingsOf: string[] = [];
  const client: Partial<CoreClient> = {
    listPlugins: async () => ({ ok: true, value: { plugins: [...plugins], restartRequired: false } }),
    getPluginSettings: async ({ params }) => {
      settingsOf.push(params.id);
      return { ok: false, error: { kind: "network", message: "none" } };
    },
  };
  const idle: (() => void)[] = [];
  const { platform } = fakePlatform({
    savesData: () => savesData,
    onIdle: (run) => {
      idle.push(run);
      return () => undefined;
    },
  });
  const { queryClient } = renderHookWithApp(() => useViewersAhead(platform), client);
  await vi.waitFor(() => expect(queryClient.getQueryData(["plugins"])).toBeDefined());
  await act(async () => undefined);
  return { idle, prepare, settingsOf, queryClient };
}

describe("useViewersAhead", () => {
  it("loads the settings of viewers and the code of texts once the app has nothing to do", async () => {
    const images = plugin("images", "enabled", "images.view", ["frame.settings"]);
    const others = [
      plugin("plain", "enabled", "plain.view", []),
      plugin("off", "disabled", "off.view", ["frame.settings"]),
    ];
    const { idle, prepare, settingsOf, queryClient } = await start([TEXTS, images, ...others]);
    expect([idle.length, settingsOf]).toEqual([1, []]);

    // Something is on its way: that comes first.
    const folder = Promise.withResolvers<number>();
    const listing = queryClient.fetchQuery({ queryKey: ["listing"], queryFn: () => folder.promise });
    act(() => idle.shift()?.());
    // Nothing is asked of the browser until it is there.
    expect([idle.length, settingsOf]).toEqual([0, []]);
    folder.resolve(1);
    await listing;
    await vi.waitFor(() => expect(idle).toHaveLength(1));
    act(() => idle.shift()?.());
    await vi.waitFor(() => expect(prepare).toHaveBeenCalled());
    // A screen reads its settings itself.
    expect(settingsOf).toEqual(["images"]);
  });

  it("loads nothing on a device that saves data", async () => {
    const { idle } = await start([TEXTS], true);
    expect(idle).toEqual([]);
  });
});
