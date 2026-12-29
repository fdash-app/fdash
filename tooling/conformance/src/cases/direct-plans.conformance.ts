import { link, mkdir, readdir, readFile, rmdir, writeFile } from "node:fs/promises";
import { join } from "node:path";
import { type JobDto, PluginCommandResultSchema } from "@fdash-app/contracts";
import { beforeAll, describe, expect, it } from "vitest";
import { type TestedCore, useTestedCore } from "../harness/core.ts";
import {
  addProposer,
  directPlan,
  PROPOSALS,
  type Proposed,
  sendByCommand,
  startProposal,
} from "../harness/direct-plugin.ts";
import { at, editOf, planOfPlugin, type TestOperation } from "../harness/operations.ts";
import { addPlugin, PLUGIN_RUNTIMES, pluginOf, runCommand } from "../harness/plugins.ts";
import { answer, change, inMedia, jobIn, refusal, stopped, submit, succeeded } from "../harness/requests.ts";
import { undo } from "../harness/undo.ts";

const useProposers = () =>
  useTestedCore({
    plugins: true,
    roots: [{ id: "media" }, { id: "films", readOnly: true }],
    async prepare({ plugins }) {
      await addProposer(plugins, "direct", "direct");
      await addProposer(plugins, "asking");
    },
  });

const jobsOf = async (core: TestedCore): Promise<readonly JobDto[]> =>
  ((await (await core.request("/jobs")).json()) as { readonly jobs: readonly JobDto[] }).jobs;

const switchTo = (core: TestedCore, plugin: string, changes: string) =>
  change(core, "PUT", `/plugins/${plugin}/changes`, { changes });

/** A plugin that the owner allows it changes files without the preview (ADR-0061); everything else is as ever. */
describe.each(PROPOSALS)("a direct plan by %s", { timeout: 60_000 }, (_way, propose) => {
  const core = useProposers();
  const file = (...names: string[]) => join(core().media, ...names);
  const write = (name: string, text: string): TestOperation => ({
    type: "writeFile",
    path: inMedia(name),
    text,
  });
  const direct = (...plan: Parameters<typeof directPlan>) => propose(core(), "direct", directPlan(...plan));
  const previewed = ({ plan, job }: Proposed) => {
    expect(job).toBeUndefined();
    expect(plan?.requiresConfirmation).toBe(true);
  };

  it("runs at once as a job like any other, and goes back like any other", async () => {
    const { job } = await direct([{ type: "mkdir", path: inMedia("made") }, write("note.txt", "written")]);
    const label = { kind: "plugin", pluginId: "direct", title: "Proposed" };
    expect(job).toMatchObject({ label });
    const done = await stopped(core(), job?.id ?? "");
    succeeded(done);
    expect(await readFile(file("note.txt"), "utf8")).toBe("written");
    expect((await jobsOf(core())).map(({ id }) => id)).toContain(done.id);
    await undo(core(), done.id);
    expect(await readdir(core().media)).not.toContain("note.txt");
    expect(await readdir(core().media)).not.toContain("made");
  });

  it("changes the part of a file that the plugin read", async () => {
    await writeFile(file("tagged.txt"), "old text");
    const { job } = await direct([await editOf(file("tagged.txt"), inMedia("tagged.txt"), 3, "new")]);
    succeeded(await stopped(core(), job?.id ?? ""));
    expect(await readFile(file("tagged.txt"), "utf8")).toBe("new text");
  });

  it("asks about a conflict before it touches the file", async () => {
    await writeFile(file("taken.txt"), "old");
    const { job } = await direct([write("taken.txt", "new")]);
    const asking = await jobIn(core(), job?.id ?? "", "waitingInput");
    expect(asking.question?.kind).toBe("conflict");
    expect(await readFile(file("taken.txt"), "utf8")).toBe("old");
    expect((await answer(core(), asking, "skip")).status).toBe(200);
    await stopped(core(), asking.id);
    expect(await readFile(file("taken.txt"), "utf8")).toBe("old");
  });

  it("is previewed when it deletes, overwrites unasked, or changes a file of several names", async () => {
    await writeFile(file("kept.txt"), "kept");
    await link(file("kept.txt"), file("second.txt"));
    previewed(await direct([{ type: "delete", path: inMedia("kept.txt") }]));
    previewed(await direct([write("kept.txt", "lost")], "overwrite"));
    previewed(await direct([write("not-there-yet.txt", "new")], "overwrite"));
    previewed(await direct([await editOf(file("kept.txt"), inMedia("kept.txt"), 2, "KE")]));
    expect(await readFile(file("kept.txt"), "utf8")).toBe("kept");
  });

  it("is previewed when the plugin may not, and nobody hears of an error", async () => {
    previewed(await propose(core(), "asking", directPlan([write("asked.txt", "x")])));
    expect(await readdir(core().media)).not.toContain("asked.txt");
  });

  it("is previewed when the plugin does not say that it needs none", async () => {
    previewed(await propose(core(), "direct", planOfPlugin([write("asked.txt", "x")])));
    expect(await readdir(core().media)).not.toContain("asked.txt");
  });
});

describe("the permission to change files without a preview", { timeout: 60_000 }, () => {
  const core = useProposers();
  const [[, byCommand], [, byTask]] = PROPOSALS;
  const folder = (name: string) => directPlan([{ type: "mkdir", path: inMedia(name) }], "skip");

  it("is taken back, also over a restart, and given again", async () => {
    expect((await pluginOf(core(), "direct"))?.permissions.changes).toBe("direct");
    expect((await switchTo(core(), "direct", "preview")).status).toBe(200);
    expect((await change(core(), "POST", "/system/restart", { mode: "now" })).status).toBe(200);
    expect(await core().ended()).toBe(75);
    await core().startAgain();
    for (const propose of [byCommand, byTask])
      expect((await propose(core(), "direct", folder("taken-back"))).plan).toBeDefined();
    // Switching it off and on is not a yes to more than that.
    expect((await change(core(), "POST", "/plugins/direct/disable")).status).toBe(200);
    expect((await change(core(), "POST", "/plugins/direct/enable")).status).toBe(200);
    expect((await byCommand(core(), "direct", folder("taken-back"))).plan).toBeDefined();
    expect(await readdir(core().media)).not.toContain("taken-back");

    expect((await switchTo(core(), "direct", "direct")).status).toBe(200);
    const { job } = await byCommand(core(), "direct", folder("given-again"));
    succeeded(await stopped(core(), job?.id ?? ""));
    expect(await readdir(core().media)).toContain("given-again");
  });

  it("is given by nobody to a plugin that does not ask for it", async () => {
    await refusal(await switchTo(core(), "asking", "direct"), 409, "CONFLICT");
    await refusal(await switchTo(core(), "nobody", "direct"), 404, "NOT_FOUND");
    await refusal(await switchTo(core(), "direct", "always"), 400, "VALIDATION_ERROR");
    expect((await byCommand(core(), "asking", folder("not-given"))).plan).toBeDefined();
  });

  it("changes nothing where the user may not write", async () => {
    const inFilms = [{ type: "mkdir", path: at("films", "new") }] as const;
    const asked = await sendByCommand(core(), "direct", planOfPlugin(inFilms));
    const told = await sendByCommand(core(), "direct", directPlan(inFilms));
    expect(told.status).toBe(asked.status);
    expect(told.status).toBeGreaterThanOrEqual(400);
    const task = await startProposal(core(), "direct", { plan: directPlan(inFilms) });
    expect((await stopped(core(), task.id)).status).toBe("failed");
    expect(await readdir(core().root("films"))).toEqual([]);
  });
});

/** Only the plugin and the owner's switch decide; no request says that a plan needs no preview. */
describe("a client that wants to leave out the preview", { timeout: 60_000 }, () => {
  const core = useProposers();
  const said = { direct: true, changes: "direct", permissions: { changes: "direct" } };
  const jobs = async () => (await jobsOf(core())).length;

  it("gets it with nothing that it adds to a request", async () => {
    const paths = [inMedia("by-client")];
    const before = await jobs();
    const made = await change(core(), "POST", "/plans/folders", { paths, ...said });
    if (made.status !== 200) await refusal(made, 400, "VALIDATION_ERROR");
    const context = { selection: [], cwd: inMedia(), layout: "dual", pointer: "fine", ...said };
    const opened = await change(core(), "POST", "/plugins/asking/commands/asking.propose", context);
    if (opened.status !== 200) await refusal(opened, 400, "VALIDATION_ERROR");
    const { form } = await runCommand(core(), "form", "asking.propose");
    const plan = JSON.stringify(directPlan([{ type: "mkdir", path: inMedia("by-client") }]));
    const body = { values: { plan }, ...said };
    const answered = await change(core(), "POST", `/plugins/asking/forms/${form.id}`, body);
    if (answered.status === 200)
      expect(PluginCommandResultSchema.parse(await answered.json()).type).toBe("plan");
    else await refusal(answered, 400, "VALIDATION_ERROR");
    expect(await jobs()).toBe(before);
    expect(await readdir(core().media)).not.toContain("by-client");
  });

  it("finds no direct plan to look at, starts it no second time and alters nothing", async () => {
    const [[, byCommand]] = PROPOSALS;
    const { job } = await byCommand(
      core(),
      "direct",
      directPlan([
        { type: "mkdir", path: inMedia("one") },
        { type: "mkdir", path: inMedia("two") },
      ]),
    );
    const planId = job?.id ?? "";
    const done = await stopped(core(), planId);
    await rmdir(join(core().media, "one"));
    const before = await jobs();
    await refusal(await core().request(`/plans/${planId}`), 410, "PLAN_EXPIRED");
    expect(await submit(core(), planId)).toEqual(done);
    const altered = await change(core(), "POST", "/jobs", { planId, excludedOperations: [0] });
    await refusal(altered, 409, "CONFLICT");
    expect(await readdir(core().media)).not.toContain("one");
    expect(await jobs()).toBe(before);
  });

  it("starts one job when it sends the same request again", async () => {
    const plan = directPlan([{ type: "mkdir", path: inMedia("once") }], "rename");
    const { form } = await runCommand(core(), "form", "direct.propose");
    const send = () =>
      change(
        core(),
        "POST",
        `/plugins/direct/forms/${form.id}`,
        { values: { plan: JSON.stringify(plan) } },
        { "idempotency-key": "direct-once" },
      );
    const answers = [await send(), await send()];
    const results = await Promise.all(answers.map((each) => each.json() as Promise<{ job: JobDto }>));
    expect(answers.map(({ status }) => status)).toEqual([200, 200]);
    const [first = "", second] = results.map(({ job }) => job.id);
    expect(second).toBe(first);
    await stopped(core(), first);
    expect((await readdir(core().media)).filter((name) => name.startsWith("once"))).toEqual(["once"]);
  });
});

/** The same plugin in both runtimes says `direct` of the folder that it makes. */
describe.each(PLUGIN_RUNTIMES)("a direct plan of a plugin in %s", { timeout: 60_000 }, (runtime) => {
  const core = useTestedCore({
    plugins: true,
    async prepare({ plugins }) {
      const commands = ["start-plan"];
      await addPlugin(plugins, "twin", runtime, { commands, changes: "direct" });
      await addPlugin(plugins, "asking", runtime, { commands });
    },
  });
  beforeAll(async () => {
    await mkdir(join(core().media, "sub"));
  });
  const planned = async (plugin: string) => {
    const { job } = await runCommand(core(), "task", `${plugin}.start-plan`, [inMedia("sub")]);
    const done = await stopped(core(), job.id);
    succeeded(done);
    return done.result ?? {};
  };

  it("runs at once only when its manifest asks for it", async () => {
    const asked = await planned("asking");
    expect([typeof asked.planId, asked.startedPlanId]).toEqual(["string", undefined]);
    expect(await readdir(core().media)).toEqual(["sub"]);
    const { planId, startedPlanId = "" } = await planned("twin");
    expect(planId).toBeUndefined();
    succeeded(await stopped(core(), startedPlanId));
    expect((await readdir(core().media)).sort()).toEqual(["from-task", "sub"]);
  });
});
