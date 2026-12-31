// @vitest-environment happy-dom
import { cleanup, fireEvent, screen } from "@testing-library/react";
import { afterEach, describe, expect, it, vi } from "vitest";
import { useRoots } from "../../features/panel/use-roots.ts";
import { WorkspaceStore } from "../../features/workspace/workspace-store.ts";
import { testModuleHost } from "../../test-support/module-host.ts";
import { renderHookWithApp, renderWithApp } from "../../test-support/render.tsx";
import { LocationsRuntime } from "./locations-runtime.ts";

afterEach(cleanup);

const root = (rootId: string, label: string, writable = true) => ({
  path: { rootId, segments: [] },
  label,
  capabilities: { writable, caseSensitive: true, supportsSymlinks: true, supportsPosixPermissions: true },
});

const at = (rootId: string) => ({ rootId, segments: [] });

function core(records: readonly unknown[] = []) {
  let stored = { revision: records.length === 0 ? 0 : 1, value: records };
  const document = () => ({
    ok: true as const,
    value: { shape: "document" as const, key: "locations", ...stored },
  });
  const client = {
    listRoots: vi.fn(async () => ({
      ok: true as const,
      value: { roots: [root("media", "Media"), root("archive", "Archive", false)] },
    })),
    getUserData: vi.fn(async () => document()),
    saveUserDocument: vi.fn(
      async ({ body: { value }, revision }: { body: { value: unknown }; revision: number }) => {
        stored = { revision: revision + 1, value: value as readonly unknown[] };
        return document();
      },
    ),
  };
  return { client, stored: () => stored.value };
}

describe("locations in the shell", () => {
  it("hands out the roots with the user's name, and the locations with the hidden mark", async () => {
    const { client } = core([{ path: at("archive"), hidden: true, name: "Old things" }]);
    const { result } = renderHookWithApp(() => useRoots(), client);
    await vi.waitFor(() => expect(result.current.data).toBeDefined());
    expect(result.current.data?.map(({ label }) => label)).toEqual(["Media", "Old things"]);
    expect(result.current.locations.map(({ label, hidden }) => [label, hidden])).toEqual([
      ["Media", undefined],
      ["Old things", true],
    ]);
  });

  it("shows every root when the records cannot be read", async () => {
    const { client } = core();
    client.getUserData.mockImplementation(async () => ({ ok: false, error: { kind: "network" } }) as never);
    const { result } = renderHookWithApp(() => useRoots(), client);
    await vi.waitFor(() => expect(result.current.locations).toHaveLength(2));
  });

  it("hides, shows again and renames from its settings page", async () => {
    const { client, stored } = core();
    const runtime = new LocationsRuntime(testModuleHost(new WorkspaceStore(), { client }));
    const stop = runtime.subscribe(() => undefined);
    const Page = runtime.settingsPage().content;
    const locations = [
      { path: at("media"), label: "Media", readOnly: false },
      { path: at("archive"), label: "Old things", originalName: "Archive", readOnly: true },
    ];
    renderWithApp(<Page locations={locations} />);

    fireEvent.click(screen.getAllByRole("switch", { name: "locations.show" })[0] as HTMLElement);
    await vi.waitFor(() => expect(stored()).toEqual([{ path: at("media"), hidden: true }]));

    fireEvent.click(screen.getAllByRole("button", { name: "locations.renameLabel" })[1] as HTMLElement);
    fireEvent.change(screen.getByRole("textbox"), { target: { value: "Attic" } });
    fireEvent.click(screen.getByRole("button", { name: "locations.save" }));
    await vi.waitFor(() => expect(stored()).toContainEqual({ path: at("archive"), name: "Attic" }));
    expect(screen.queryByRole("textbox")).toBeNull();

    fireEvent.click(screen.getAllByRole("button", { name: "locations.renameLabel" })[1] as HTMLElement);
    fireEvent.click(screen.getByRole("button", { name: "locations.original" }));
    await vi.waitFor(() => expect(stored()).toEqual([{ path: at("media"), hidden: true }]));
    stop();
  });
});
