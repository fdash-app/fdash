import type { JobDto } from "@fdash-app/contracts";
import { describe, expect, it } from "vitest";
import { CommandRegistry } from "../../commands/command-registry.ts";
import { jobTile } from "../../jobs/job-tiles.ts";
import { isReservedChord } from "../../keymap/reserved-chords.ts";
import { MODULE_REGISTRY } from "../registry.ts";
import { type UndoContext, undoCommands } from "./undo-commands.ts";
import { UNDO_MODULE } from "./undo-module.ts";
import { canUndo, undoStateOf } from "./undo-state.ts";

let made = 0;
function job(id: string, extra: Partial<JobDto> = {}): JobDto {
  made += 1;
  return {
    id,
    kind: "plan",
    status: "succeeded",
    label: { kind: "text", text: `Job ${id}` },
    progress: { phase: "working", bytesDone: 0, itemsDone: 1 },
    createdAt: made,
    attempt: 1,
    undoable: true,
    ...extra,
  };
}

const states = (jobs: readonly JobDto[]) => jobs.map((each) => undoStateOf(each, jobs));
const undoable = (jobs: readonly JobDto[]) =>
  jobs.filter((each) => canUndo(each, jobs)).map((each) => each.id);

describe("what became of a job", () => {
  it("is undone once an undo of it succeeded, partly with skipped items or a stopped undo", () => {
    expect(states([job("a"), job("u", { undoes: "a" })])).toEqual(["undone", undefined]);
    expect(states([job("a"), job("u", { undoes: "a", result: { itemsSkipped: 2 } })])[0]).toBe("partly");
    expect(states([job("a"), job("u", { undoes: "a", undoesPartly: true })])[0]).toBe("partly");
    expect(states([job("a"), job("u", { undoes: "a", status: "cancelled" })])[0]).toBe("partly");
    const nothing = { phase: "working", bytesDone: 0, itemsDone: 0 } as const;
    expect(states([job("a"), job("u", { undoes: "a", status: "failed", progress: nothing })])[0]).toBe(
      undefined,
    );
  });

  it("is what it was once the undo was undone, however long the chain and in whatever order the list is", () => {
    const [a, u, r, uu] = [
      job("a"),
      job("u", { undoes: "a" }),
      job("r", { undoes: "u" }),
      job("uu", { undoes: "r" }),
    ];
    expect(undoable([a, u, r])).toEqual(["a", "r"]);
    expect(undoable([r, u, a])).toEqual(["r", "a"]);
    expect(undoable([u, uu, a, r])).toEqual(["u", "uu"]);
  });

  it("counts a second undo that brought the rest", () => {
    const jobs = [
      job("a"),
      job("u1", { undoes: "a", result: { itemsSkipped: 1 } }),
      job("u2", { undoes: "a" }),
    ];
    expect(states(jobs)[0]).toBe("undone");
  });
});

describe("Undo", () => {
  function setup(jobs: readonly JobDto[]) {
    const shown: string[] = [];
    const registry = new CommandRegistry<UndoContext>();
    const controls = { jobs: () => jobs, preview: (target: JobDto) => void shown.push(target.id) };
    for (const command of undoCommands(controls)) registry.register(command);
    return { registry, shown };
  }
  const context = (extra: Partial<UndoContext> = {}) => extra as UndoContext;

  it("applies to a job that may have something to take back, unless its undo is at work or done", async () => {
    const jobs = [
      job("a"),
      job("old", { undoable: false }),
      job("nothing", { undoable: undefined as never }),
      job("busy"),
      job("u", { undoes: "busy", status: "running", undoable: undefined as never }),
    ];
    const { registry, shown } = setup(jobs);
    const enabled = jobs.filter(({ id }) => registry.isEnabled("job.undo", context({ targetJobId: id })));
    expect(enabled.map(({ id }) => id)).toEqual(["a"]);
    expect(registry.isEnabled("job.undo", context())).toBe(false);
    await registry.execute("job.undo", context({ focusedJobId: "a" }));
    expect(shown).toEqual(["a"]);
  });

  it("of the last job goes one job further back each time and never takes an undo back", async () => {
    const [a, b] = [job("a", { finishedAt: 50 }), job("b", { finishedAt: 40 })];
    const first = setup([a, b]);
    await first.registry.execute("job.undoLast", context());
    const second = setup([a, b, job("u", { undoes: "a", finishedAt: 60 })]);
    await second.registry.execute("job.undoLast", context());
    const partly = setup([a, b, job("u", { undoes: "a", finishedAt: 60, undoesPartly: true })]);
    await partly.registry.execute("job.undoLast", context());
    await partly.registry.execute("job.undo", context({ targetJobId: "a" }));
    expect([...first.shown, ...second.shown, ...partly.shown]).toEqual(["a", "b", "b", "a"]);
    expect(setup([]).registry.isEnabled("job.undoLast", context())).toBe(false);
  });

  it("of the last job names a newer one that it passes because it cannot be undone", async () => {
    const passedBy = (...newer: JobDto[]) => {
      const passed: (string | undefined)[] = [];
      const jobs = [job("a", { finishedAt: 50 }), ...newer];
      const controls = {
        jobs: () => jobs,
        preview: (_: JobDto, other?: JobDto) => void passed.push(other?.id),
      };
      void undoCommands(controls)
        .find(({ id }) => id === "job.undoLast")
        ?.run(context());
      return passed;
    };
    const never = (id: string, extra: Partial<JobDto> = {}) =>
      job(id, { undoable: undefined as never, finishedAt: 60, ...extra });
    expect(passedBy()).toEqual([undefined]);
    expect(passedBy(never("copy"), never("delete", { finishedAt: 70 }))).toEqual(["delete"]);
    expect(passedBy(never("upload", { kind: "upload" }), never("older", { finishedAt: 40 }))).toEqual([
      "upload",
    ]);
    expect(passedBy(job("old", { undoable: false, finishedAt: 60 }))).toEqual(["old"]);
    // Those changed nothing, go on in another job, or were taken back.
    const nothing = { phase: "working", bytesDone: 0, itemsDone: 0 } as const;
    expect(
      passedBy(
        never("download", { kind: "download" }),
        never("runs", { status: "running" }),
        never("failed at once", { status: "failed", progress: nothing }),
        never("retried", { status: "failed", retriedAs: "a" }),
        job("undone", { finishedAt: 60 }),
        never("undo", { undoes: "undone", undoable: true }),
      ),
    ).toEqual([undefined]);
  });

  it("of the last job is that of the focused row while the jobs list has the focus", async () => {
    const jobs = [job("a", { finishedAt: 40 }), job("b", { finishedAt: 50 }), job("no", { undoable: false })];
    const { registry, shown } = setup(jobs);
    await registry.execute("job.undoLast", context({ focusedJobId: "a" }));
    expect(shown).toEqual(["a"]);
    expect(registry.isEnabled("job.undoLast", context({ focusedJobId: "no" }))).toBe(false);
  });

  it("is the glyph of a tile it applies to, after the actions of failed jobs", () => {
    const actions = Object.values(MODULE_REGISTRY).flatMap(({ module }) => module.jobActions ?? []);
    const jobs = [job("a"), job("f", { status: "failed" }), job("d"), job("u", { undoes: "d" })];
    const leads = jobs.map((each) => jobTile(each, actions, jobs).leadCommandId);
    expect([leads[0], leads[2], leads[3]]).toEqual(["job.undo", undefined, "job.undo"]);
    expect(UNDO_MODULE.jobActions?.[0]).toMatchObject({ row: true, card: true });
  });

  it("has a key that no other command has and that the browser leaves to the page", () => {
    const keys = Object.values(UNDO_MODULE.keymap ?? {}).flat();
    expect(keys).toEqual(["Ctrl+Z"]);
    expect(keys.some(isReservedChord)).toBe(false);
  });
});
