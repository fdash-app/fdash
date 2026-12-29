import { randomUUID } from "node:crypto";
import { mkdir, writeFile } from "node:fs/promises";
import { join } from "node:path";
import {
  type ConflictPolicyDto,
  type JobDto,
  JobSchema,
  type PlanDto,
  PlanSchema,
  PluginCommandResultSchema,
  ScreenUpdateSchema,
} from "@fdash-app/contracts";
import { expect } from "vitest";
import type { TestedCore } from "./core.ts";
import { EventClient } from "./events.ts";
import { planOfPlugin, type TestOperation } from "./operations.ts";
import { runCommand } from "./plugins.ts";
import { change, stopped, succeeded } from "./requests.ts";

/** It proposes any plan in each way there is: after a form, from a task and from a task that its screen starts. */
const SERVER = `export default {
  create: (host) => ({
    lifecycle: {
      hello: () => ({ apiVersion: "0.7.2", requires: [], uses: ["forms", "screens", "frame.tasks"] }),
      activate() {},
      deactivate() {},
    },
    commands: {
      invoke(_call, { commandId, formValues }) {
        if (formValues !== undefined) return { tag: "submitPlan", val: JSON.parse(formValues.plan) };
        const schema = { type: "object", properties: { plan: { type: "string" } }, required: ["plan"] };
        return { tag: "openForm", val: { title: "Which plan?", schema, submitCommand: commandId } };
      },
    },
    tasks: { run: (_call, { input }) => ({ plan: input.plan }) },
    screens: {
      async run(call, { opening }) {
        const calls = [{ name: "startTask", id: 1, taskId: "propose", input: opening.state }];
        const elements = [{ type: "text", id: "text", text: "Proposed" }];
        host.screen.update(call.id, { version: 1, answers: 0, elements, calls });
        for (;;) await host.screen.next(call.id);
      },
    },
  }),
};
`;

/** Adds such a plugin; `changes` is what its manifest asks for. */
export async function addProposer(plugins: string, id: string, changes?: "direct"): Promise<void> {
  const folder = join(plugins, id);
  await mkdir(folder, { recursive: true });
  const manifest = {
    ...{ id, name: `Plugin ${id}`, version: "1.0.0", api: "^0.7.2", entry: { server: "server.js" } },
    capabilities: { uses: ["forms", "screens", "frame.tasks"] },
    permissions: { fs: "none", network: [], ...(changes === undefined ? {} : { changes }) },
    contributes: {
      commands: [{ id: `${id}.propose`, title: "Propose", placements: ["palette"] }],
      screens: [{ id: `${id}.screen`, title: "Propose" }],
    },
  };
  await writeFile(join(folder, "manifest.json"), JSON.stringify(manifest));
  await writeFile(join(folder, "server.js"), SERVER);
}

/** What became of a proposed plan: a job that runs already, or the plan as the user sees it first. */
export type Proposed =
  { readonly job: JobDto; readonly plan?: undefined } | { readonly plan: PlanDto; readonly job?: undefined };

/** A plan of which the plugin says that it needs no preview. */
export const directPlan = (operations: readonly TestOperation[], policy: ConflictPolicyDto = "ask") => ({
  ...planOfPlugin(operations, policy),
  direct: true,
});

/** Answers the form of the command with the plan, whatever the core makes of it. */
export async function sendByCommand(core: TestedCore, plugin: string, plan: object): Promise<Response> {
  const { form } = await runCommand(core, "form", `${plugin}.propose`);
  const values = { plan: JSON.stringify(plan) };
  return change(core, "POST", `/plugins/${plugin}/forms/${form.id}`, { values });
}

async function byCommand(core: TestedCore, plugin: string, plan: object): Promise<Proposed> {
  const response = await sendByCommand(core, plugin, plan);
  const text = await response.text();
  expect(response.status, text).toBe(200);
  const result = PluginCommandResultSchema.parse(JSON.parse(text));
  if (result.type === "task") return { job: result.job };
  if (result.type === "plan") return { plan: result.plan };
  throw new Error(`The answer to the form is '${result.type}'`);
}

/** Starts the task as a page of the plugin does. */
export async function startProposal(core: TestedCore, plugin: string, input: unknown): Promise<JobDto> {
  const response = await change(core, "POST", `/plugins/${plugin}/tasks/propose`, { input });
  const text = await response.text();
  expect(response.status, text).toBe(200);
  return JobSchema.parse(JSON.parse(text));
}

async function byTask(core: TestedCore, plugin: string, plan: object): Promise<Proposed> {
  const { id } = await startProposal(core, plugin, { plan });
  const task = await stopped(core, id);
  succeeded(task);
  const { planId, startedPlanId } = task.result ?? {};
  if (startedPlanId !== undefined) {
    expect(planId).toBeUndefined();
    const response = await core.request(`/jobs/${startedPlanId}`);
    expect(response.status).toBe(200);
    return { job: JobSchema.parse(await response.json()) };
  }
  const response = await core.request(`/plans/${planId}`);
  expect(response.status).toBe(200);
  return { plan: PlanSchema.parse(await response.json()) };
}

/** Opens the screen and does what it asks for, as the web app does. */
async function byScreen(core: TestedCore, plugin: string, plan: object): Promise<Proposed> {
  const events = await EventClient.welcomed(core);
  const session = randomUUID();
  const opening = { locale: "en", state: { plan } };
  const screen = `/plugins/${plugin}/screens/${plugin}.screen`;
  expect((await change(core, "POST", screen, { session, opening })).status).toBe(204);
  const { payload } = await events.next("screen.changed", (message) => message.payload.session === session);
  const [call] = ScreenUpdateSchema.parse(payload.update).calls ?? [];
  if (call?.name !== "startTask") throw new Error("The screen starts no task");
  return byTask(core, plugin, (call.input as { readonly plan: object }).plan);
}

/** The ways a plugin proposes a plan. */
export const PROPOSALS = [
  ["a command", byCommand],
  ["a task", byTask],
  ["a screen", byScreen],
] as const;
