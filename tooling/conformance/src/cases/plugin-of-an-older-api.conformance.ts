import { readdir, readFile, writeFile } from "node:fs/promises";
import { dirname, join } from "node:path";
import { writeZip } from "@fdash-app/bench/zip-fixture";
import { pluginRuntime, routes, StagedPluginSchema } from "@fdash-app/contracts";
import { describe, expect, it } from "vitest";
import { useTestedCore } from "../harness/core.ts";
import { pluginOf, runCommand, sendCommand } from "../harness/plugins.ts";
import { CSRF, change, getJob, inMedia, jobIn, refusal, resume, succeeded } from "../harness/requests.ts";

const { PLUGIN_API_VERSION } = pluginRuntime;
/** The range of a plugin that nobody built again for the line of this fdash. */
const OLDER = "^0.6.2";

/** It counts what it stored, asks in a task, and leaves a job that waits for Start. */
const SERVER = `export default {
  create: (host) => ({
    lifecycle: {
      hello: () => ({ apiVersion: "${PLUGIN_API_VERSION}", requires: [], uses: ["jobs.drafts", "operation.streams"] }),
      activate() {},
      deactivate() {},
    },
    commands: {
      async invoke(call, { commandId }) {
        if (commandId === "keeper.ask") return { tag: "startTask", val: { taskId: "ask", input: null, label: "Ask" } };
        if (commandId === "keeper.wait") {
          const folder = { segments: [{ tag: "text", val: "made" }] };
          const operation = { operationId: "make", input: null, inputs: [], declaredOutputs: [folder] };
          return { tag: "createDraft", val: { title: "Make", operations: [operation], conflictPolicy: "ask" } };
        }
        const count = JSON.stringify(((await host.kv.get(call.id, "user", "count")) ?? 0) + 1);
        await host.kv.set(call.id, "user", "count", JSON.parse(count));
        return { tag: "showMessage", val: { level: "info", text: count } };
      },
    },
    tasks: {
      async run(call) {
        const choices = [{ id: "on", label: "Go on" }];
        const { choice } = await host.job.ask(call.id, { title: "Ask", message: "Go on?", choices });
        return { report: { columns: [{ id: "choice", title: "Choice", kind: "text" }], rows: [{ choice }] } };
      },
    },
    operations: { run: (call, { outputs: [folder] }) => host.outputs.mkdir(call.id, folder) },
  }),
};
`;

const manifestOf = (version: string, api: string) => {
  const command = (name: string) => ({ id: `keeper.${name}`, title: name, placements: ["palette"] });
  return JSON.stringify({
    ...{ id: "keeper", name: "Keeper", version, api, entry: { server: "server.js" } },
    capabilities: { requires: [], uses: ["jobs.drafts", "operation.streams"] },
    contributes: {
      commands: ["count", "ask", "wait"].map(command),
      operations: [{ id: "make", title: "Make", output: "directory" }],
    },
  });
};

/** What becomes of an installed plugin when fdash is upgraded and does not have its version of the plugin API any more (ADR-0020). */
describe("a plugin made for an older plugin API", { timeout: 60_000 }, () => {
  const core = useTestedCore();
  const [current, jobs] = [`^${PLUGIN_API_VERSION}`, { asking: "", impatient: "", waiting: "" }];

  const upload = async (version: string, api: string) => {
    const file = join(dirname(core().media), `keeper-${version}.fdplug`);
    const files = { "manifest.json": manifestOf(version, api), "server.js": SERVER };
    await writeZip(
      file,
      Object.entries(files).map(([name, text]) => ({ name, read: () => Promise.resolve(Buffer.from(text)) })),
    );
    const headers = { ...CSRF, "content-type": "application/octet-stream" };
    const body = new Uint8Array(await readFile(file));
    return core().request(`/plugins?name=keeper-${version}.fdplug`, { method: "POST", headers, body });
  };
  const end = async () => {
    expect((await change(core(), "POST", "/system/restart", { mode: "now" })).status).toBe(200);
    expect(await core().ended()).toBe(75);
  };
  const install = async (version: string) => {
    const { token } = StagedPluginSchema.parse(await (await upload(version, current)).json());
    expect((await change(core(), "POST", `/plugins/staged/${token}/confirm`)).status).toBe(200);
    await end();
    await core().startAgain();
  };
  const count = async () => (await runCommand(core(), "message", "keeper.count")).text;
  const start = (id: string) =>
    change(core(), "POST", `/jobs/drafts/${id}/start`, { targetDir: inMedia(), conflictPolicy: "ask" });

  it("leaves data, questions and a job that waits for Start", async () => {
    await install("1.0.0");
    expect(await count()).toBe("1");
    for (const name of ["asking", "impatient"] as const) {
      jobs[name] = (await runCommand(core(), "task", "keeper.ask")).job.id;
      await jobIn(core(), jobs[name], "waitingInput");
    }
    expect((await sendCommand(core(), "keeper.wait")).status).toBe(200);
    const listed = await (await core().request("/jobs?status=draft")).json();
    jobs.waiting = routes.listJobs.response.parse(listed).jobs[0]?.id ?? "";
    // The upgrade of fdash: what is installed is made for a version that this core does not have.
    await end();
    const installed = join(core().config, "plugins/keeper/1.0.0/manifest.json");
    await writeFile(installed, manifestOf("1.0.0", OLDER));
    await core().startAgain();
  });

  it("is not run, and the list says why", async () => {
    const reason = `requires plugin API ${OLDER}; this fdash implements ${PLUGIN_API_VERSION}`;
    const plugin = await pluginOf(core(), "keeper");
    expect(plugin).toMatchObject({ name: "Keeper", version: "1.0.0", status: "failed", reason });
    await refusal(await sendCommand(core(), "keeper.count"), 502, "PLUGIN_ERROR");
    // Nor does fdash take another package of its kind.
    expect((await refusal(await upload("1.0.1", OLDER), 400, "VALIDATION_ERROR")).message).toContain(reason);
  });

  it("has its jobs still, which do not go on without it", async () => {
    expect((await getJob(core(), jobs.asking)).status).toBe("interrupted");
    // Who does not wait for the update has to start this one anew: a task that failed is not tried again.
    const { status, error } = await resume(core(), jobs.impatient);
    expect([status, error?.code]).toEqual(["failed", "PLUGIN_ERROR"]);
    await refusal(await start(jobs.waiting), 400, "VALIDATION_ERROR");
    expect((await getJob(core(), jobs.waiting)).status).toBe("draft");
    expect(await readdir(core().media)).toEqual([]);
  });

  it("goes on with its data and its jobs once it is updated", async () => {
    await install("1.1.0");
    expect(await pluginOf(core(), "keeper")).toMatchObject({ status: "enabled", version: "1.1.0" });
    expect(await count()).toBe("2");
    await resume(core(), jobs.asking);
    expect((await jobIn(core(), jobs.asking, "waitingInput", "failed")).status).toBe("waitingInput");
    expect((await start(jobs.waiting)).status).toBe(200);
    succeeded(await jobIn(core(), jobs.waiting, "succeeded", "failed"));
    expect(await readdir(core().media)).toEqual(["made"]);
  });
});
