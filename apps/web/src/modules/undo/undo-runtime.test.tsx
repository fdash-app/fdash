// @vitest-environment happy-dom
import type { JobDto, UndoPreviewDto } from "@fdash-app/contracts";
import type { CoreClient, CoreClientError } from "@fdash-app/web-core";
import { act, cleanup, fireEvent, screen, within } from "@testing-library/react";
import { useEffect, useReducer } from "react";
import { afterEach, describe, expect, it, vi } from "vitest";
import { WorkspaceStore } from "../../features/workspace/workspace-store.ts";
import { createI18n } from "../../i18n/i18n.ts";
import { testModuleHost } from "../../test-support/module-host.ts";
import { renderWithApp } from "../../test-support/render.tsx";
import { UndoRuntime } from "./undo-runtime.ts";

afterEach(cleanup);

const { t } = createI18n();
const at = (...segments: string[]) => ({ rootId: "media", segments });

const moved: JobDto = {
  id: "j",
  kind: "plan",
  status: "succeeded",
  label: { kind: "move", items: { names: ["a.mkv"], count: 1 }, target: at("Movies") },
  progress: { phase: "working", bytesDone: 0, itemsDone: 1 },
  createdAt: 1,
  attempt: 1,
  undoable: true,
};

const PREVIEW: UndoPreviewDto = {
  plan: {
    id: "plan",
    title: "Undo",
    origin: { kind: "core" },
    operations: [
      { type: "move", from: at("Movies", "a.mkv"), to: at("in", "a.mkv") },
      { type: "delete", path: at("Movies") },
    ],
    conflictPolicy: "skip",
    requiresConfirmation: true,
  },
  lostOthers: [0],
  leftOut: [
    { path: at("Movies", "b.mkv"), to: at("in", "b.mkv"), reason: "changed" },
    { path: at("Movies", "c.mkv"), reason: "of a later core" },
    { path: at("Movies", "Extras"), reason: "folderChanged" },
  ],
  leftOutCount: 5,
};

type Answer<T> =
  { readonly ok: true; readonly value: T } | { readonly ok: false; readonly error: CoreClientError };

const refused = (reason: string): Answer<never> => ({
  ok: false,
  error: { kind: "api", code: "UNSUPPORTED", message: "x", details: { reason } } as CoreClientError,
});

function Shell({ runtime }: { readonly runtime: UndoRuntime }) {
  const [, changed] = useReducer((count: number) => count + 1, 0);
  useEffect(() => runtime.subscribe(changed), [runtime]);
  return runtime.overlay();
}

async function setup(
  answer: Answer<UndoPreviewDto> | Promise<Answer<UndoPreviewDto>>,
  submitted?: Answer<JobDto>,
  press: { readonly newer?: JobDto } = {},
) {
  const client = {
    undoJob: vi.fn(async () => answer),
    submitJob: vi.fn(async (_request: unknown) => submitted ?? { ok: true as const, value: moved }),
    discardPlan: vi.fn(async () => ({ ok: true as const, value: undefined })),
  };
  const notices: string[] = [];
  const reloadJobs = vi.fn();
  const runtime = new UndoRuntime(
    testModuleHost(new WorkspaceStore(), {
      client: client as unknown as Partial<CoreClient>,
      t,
      jobs: () => (press.newer === undefined ? [moved] : [moved, press.newer]),
      notify: (message) => void notices.push(message),
      reloadJobs,
    }),
  );
  renderWithApp(<Shell runtime={runtime} />);
  await act(async () => {
    const [id, context] =
      press.newer === undefined ? ["job.undo", { targetJobId: "j" }] : ["job.undoLast", {}];
    await runtime.commands.find((command) => command.id === id)?.run(context as never);
  });
  return { runtime, client, notices, reloadJobs };
}

/** Everything the open dialog says. */
const dialogText = () => screen.getByRole("dialog").textContent;

const cancelHasFocus = () => {
  const cancel = screen.getByRole("button", { name: "Cancel" });
  return cancel.ownerDocument.activeElement === cancel;
};

const press = (name: string) => act(async () => void fireEvent.click(screen.getByRole("button", { name })));

describe("the preview of an undo", () => {
  it("says what goes back, what stays and why, before anything is started", async () => {
    const { client } = await setup({ ok: true, value: PREVIEW });
    const dialog = within(screen.getByRole("dialog", { name: 'Undo: Move "a.mkv" to /media/Movies' }));
    expect(dialogText()).toContain("2 items go back. 5 stay as they are.");
    const steps = within(dialog.getByRole("list", { name: "Goes back" })).getAllByRole("checkbox");
    expect(steps).toHaveLength(2);
    expect(dialogText()).toContain("The file it replaced stays lost.");
    expect(dialogText()).toContain("It changed since the job.");
    expect(dialogText()).toContain("fdash cannot tell whether this is still the same item.");
    expect(dialogText()).toContain("And 2 more.");
    expect(dialogText()).toContain("Something in it changed since the job.");
    expect(client.submitJob).not.toHaveBeenCalled();
    await press("Cancel");
    expect(screen.queryByRole("dialog")).toBeNull();
    expect(client.discardPlan).toHaveBeenCalledWith({ params: { id: "plan" } });
  });

  it("of the last job names a newer one that cannot be undone", async () => {
    const newer: JobDto = {
      ...moved,
      id: "newer",
      label: { kind: "delete", items: { names: ["b.txt"], count: 1 } },
      createdAt: 2,
    };
    const { undoable: _, ...deleted } = newer;
    await setup({ ok: true, value: PREVIEW }, undefined, { newer: deleted });
    expect(screen.getByRole("dialog", { name: 'Undo: Move "a.mkv" to /media/Movies' })).toBeTruthy();
    expect(dialogText()).toContain(
      'The last job, Delete "b.txt", cannot be undone. This is the one before it.',
    );
    expect(cancelHasFocus()).toBe(true);
    cleanup();
    await setup({ ok: true, value: PREVIEW });
    expect(dialogText()).not.toContain("cannot be undone");
    expect(cancelHasFocus()).toBe(true);
  });

  it("starts the undo without the steps that are not ticked", async () => {
    const { client, reloadJobs } = await setup({ ok: true, value: PREVIEW });
    await act(
      async () => void fireEvent.click(screen.getByRole("checkbox", { name: "Remove /media/Movies" })),
    );
    expect(dialogText()).toContain("1 of 2 will go back.");
    await press("Undo 1 item");
    expect(client.submitJob).toHaveBeenCalledWith({ body: { planId: "plan", excludedOperations: [1] } });
    expect(screen.queryByRole("dialog")).toBeNull();
    expect(reloadJobs).toHaveBeenCalled();
    expect(client.discardPlan).not.toHaveBeenCalled();
  });

  it("stays with the reason when the core refuses the start, and tells of an answer that got lost", async () => {
    const { notices } = await setup({ ok: true, value: PREVIEW }, refused("otherDisk"));
    await press("Undo 2 items");
    expect(screen.getByRole("alert").textContent).toBe("Another disk is at the place where the job worked.");
    expect(notices).toEqual([]);
    cleanup();
    const lost = await setup(
      { ok: true, value: PREVIEW },
      { ok: false, error: { kind: "network", message: "x" } },
    );
    await press("Undo 2 items");
    expect(screen.queryByRole("dialog")).toBeNull();
    expect(lost.notices).toHaveLength(1);
    expect(lost.reloadJobs).toHaveBeenCalled();
  });

  it("only says why when nothing can go back or the core does not undo the job", async () => {
    const { plan: _plan, ...rest } = PREVIEW;
    await setup({ ok: true, value: { ...rest, lostOthers: [] } });
    expect(dialogText()).toContain("Nothing is left to undo. 5 stay as they are.");
    expect(screen.queryByRole("button", { name: /^Undo/ })).toBeNull();
    await press("Close");
    cleanup();
    await setup(refused("noRecords"));
    expect(screen.getByRole("alert").textContent).toMatch(/before fdash kept what an undo needs/);
    cleanup();
    await setup(refused("undoRunning"));
    expect(screen.getByRole("alert").textContent).toMatch(/An undo of this job has not ended yet/);
  });

  it("says when the core did not look at everything", async () => {
    const early = /The folders hold more than a preview looks at/;
    await setup({ ok: true, value: PREVIEW });
    expect(dialogText()).not.toMatch(early);
    cleanup();
    await setup({ ok: true, value: { ...PREVIEW, stoppedEarly: true } });
    expect(dialogText()).toMatch(early);
  });

  it("gives a plan up that comes after the dialog was closed", async () => {
    let answer: (value: Answer<UndoPreviewDto>) => void = () => undefined;
    const { client } = await setup(new Promise((resolve) => (answer = resolve)));
    expect(dialogText()).toContain("Looking at what can go back…");
    await press("Cancel");
    await act(async () => answer({ ok: true, value: PREVIEW }));
    expect(screen.queryByRole("dialog")).toBeNull();
    expect(client.discardPlan).toHaveBeenCalledTimes(1);
  });
});

it("a job's row says what became of it, and that an older job cannot be undone", () => {
  const undo: JobDto = { ...moved, id: "u", undoes: "j", createdAt: 2 };
  const old: JobDto = { ...moved, id: "old", undoable: false };
  const runtime = new UndoRuntime(
    testModuleHost(new WorkspaceStore(), { t, jobs: () => [moved, undo, old] }),
  );
  const detail = (job: JobDto) => runtime.jobDetail({ job, formats: undefined as never, now: 0 });
  expect([moved, undo, old].map(detail)).toEqual([
    "Undone",
    null,
    "Cannot be undone: it ran before fdash kept what an undo needs",
  ]);
});

it("the row of an undo says how much went back, and that of its undo what was done again", () => {
  const plan = (operations: NonNullable<JobDto["plan"]>["operations"]) => ({ ...PREVIEW.plan!, operations });
  const step = (from: string, to: string, name: string) =>
    ({ type: "move", from: at(from, name), to: at(to, name) }) as const;
  const job = { ...moved, plan: plan([step("in", "Movies", "a"), step("in", "Movies", "b")]) };
  const undo = { ...moved, id: "u", undoes: "j", createdAt: 2, undoesPartly: true as const };
  const back = { ...undo, plan: plan([step("Movies", "in", "a")]) };
  const again = { ...moved, id: "r", undoes: "u", createdAt: 3, plan: job.plan };
  const jobs = [job, back, again];
  const runtime = new UndoRuntime(testModuleHost(new WorkspaceStore(), { t, jobs: () => jobs }));
  const detail = (each: JobDto) => runtime.jobDetail({ job: each, formats: undefined as never, now: 0 });
  expect(detail(back)).toBe("1 of 2 items went back · Undone");
  expect(detail(again)).toBe("2 items done again");
});
