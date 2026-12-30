// @vitest-environment happy-dom
import type { ChangedFileDto } from "@fdash-app/contracts";
import type { CoreClient, CoreSignal } from "@fdash-app/web-core";
import { cleanup, fireEvent, render, screen, waitFor } from "@testing-library/react";
import { createElement } from "react";
import { afterEach, describe, expect, it, vi } from "vitest";
import { WorkspaceStore } from "../../features/workspace/workspace-store.ts";
import { testModuleHost } from "../../test-support/module-host.ts";
import { UnsavedRuntime } from "./unsaved-runtime.ts";

afterEach(cleanup);

const changed = (id: string, name: string, changedAt: number): ChangedFileDto => ({
  id,
  path: { rootId: "media", segments: [name] },
  plugin: "text-editor",
  original: { sha256: "0".repeat(64), size: 1, step: 0 },
  lastStep: 1,
  size: 2,
  startedAt: 1,
  changedAt,
  claim: { id: "claim", view: "view" },
});
const FIRST = changed("a", "first.txt", 1);
const SECOND = changed("b", "second.txt", 2);

const t = ((key: string, values?: { name?: string }) =>
  values?.name === undefined ? key : `${key} ${values.name}`) as never;

function setup(kept: ChangedFileDto[] = [FIRST, SECOND]) {
  let items = kept;
  let hear: (signal: CoreSignal) => void = () => undefined;
  const discardChangedFile = vi.fn<CoreClient["discardChangedFile"]>(async ({ params }) => {
    items = items.filter((file) => file.id !== params.id);
    return { ok: true, value: null as never };
  });
  const editFile = vi.fn();
  const notify = vi.fn();
  const stop = vi.fn();
  const host = testModuleHost(new WorkspaceStore(), {
    t,
    editFile,
    notify,
    client: {
      listChangedFiles: async () => ({ ok: true, value: { items, inUse: ["b"] } }),
      discardChangedFile,
      subscribe: (listener) => {
        hear = listener;
        return stop;
      },
    },
  });
  const runtime = new UnsavedRuntime(host);
  let view: ReturnType<typeof render> | undefined;
  const draw = () => {
    const overlay = createElement("div", null, runtime.overlay());
    if (view === undefined) view = render(overlay);
    else view.rerender(overlay);
  };
  const leave = runtime.subscribe(draw);
  const [command] = runtime.commands;
  const enabled = () => command?.isEnabled?.({} as never);
  const open = () => command?.run({} as never);
  return {
    runtime,
    enabled,
    open,
    editFile,
    notify,
    discardChangedFile,
    leave,
    stop,
    hear: (s: CoreSignal) => hear(s),
  };
}

const press = (name: string) => fireEvent.click(screen.getByRole("button", { name }));

describe("the list of unsaved changes", () => {
  it("is offered only while a file has some, as the events say", async () => {
    const it_ = setup([]);
    expect(it_.enabled()).toBe(false);
    it_.hear({
      type: "event",
      message: { type: "changedFile.changed", payload: { file: FIRST } } as never,
    });
    expect(it_.enabled()).toBe(true);
    it_.hear({
      type: "event",
      message: { type: "changedFile.changed", payload: { file: FIRST, ended: "saved" } } as never,
    });
    expect(it_.enabled()).toBe(false);
  });

  it("lists the newest first and opens a file in its editor", async () => {
    const it_ = setup();
    await waitFor(() => expect(it_.enabled()).toBe(true));
    void it_.open();
    const names = screen.getAllByRole("region").map((region) => region.getAttribute("aria-label"));
    expect(names).toEqual(["second.txt", "first.txt"]);
    press("unsavedList.openFile first.txt");
    expect(it_.editFile).toHaveBeenCalledWith(FIRST.path);
    expect(screen.queryByRole("dialog")).toBeNull();
  });

  it("discards only after the question, and says when the file is open somewhere", async () => {
    const it_ = setup();
    await waitFor(() => expect(it_.enabled()).toBe(true));
    void it_.open();
    press("unsavedList.discardFile second.txt");
    expect(screen.getByRole("alertdialog").textContent).toContain("unsavedList.inUse");
    press("unsavedList.cancel");
    expect(it_.discardChangedFile).not.toHaveBeenCalled();
    press("unsavedList.discardFile second.txt");
    press("unsavedList.confirm");
    await waitFor(() => expect(screen.queryByRole("region", { name: "second.txt" })).toBeNull());
    expect(it_.discardChangedFile).toHaveBeenCalledWith({ params: { id: "b" }, query: { lastStep: "1" } });
  });

  it("keeps what was typed after the question was asked, and says so", async () => {
    const it_ = setup();
    await waitFor(() => expect(it_.enabled()).toBe(true));
    it_.discardChangedFile.mockResolvedValueOnce({
      ok: false,
      error: { kind: "api", code: "CONFLICT", message: "claimed" },
    } as never);
    void it_.open();
    press("unsavedList.discardFile second.txt");
    press("unsavedList.confirm");
    await waitFor(() =>
      expect(it_.notify).toHaveBeenCalledWith("unsavedList.typedSince second.txt", "error"),
    );
    expect(screen.getByRole("region", { name: "second.txt" })).toBeTruthy();
  });

  it("stops listening with its last listener", () => {
    const it_ = setup();
    it_.leave();
    expect(it_.stop).toHaveBeenCalled();
  });
});
