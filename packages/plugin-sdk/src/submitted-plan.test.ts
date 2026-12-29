import { describe, expect, it } from "vitest";
import { actions, definePlugin } from "./define-plugin.ts";
import type { Plan } from "./generated/runtime-types.ts";
import { createPluginHarness } from "./testing/harness.ts";

const plan: Plan = {
  title: "Save",
  operations: [{ tag: "mkdir", val: { path: { rootId: "media", mounts: [], segments: [] } } }],
  conflictPolicy: "ask",
};

const manifest = {
  id: "demo",
  name: "Demo",
  version: "1.0.0",
  api: "^0.7.2",
  capabilities: { requires: ["commands", "tasks"] },
  permissions: { fs: "read", changes: "direct" },
  contributes: {
    commands: [
      { id: "demo.shown", title: "Shown", placements: ["palette"] },
      { id: "demo.direct", title: "Direct", placements: ["palette"] },
    ],
  },
};

const harness = () =>
  createPluginHarness(
    definePlugin({
      requires: ["commands", "tasks"],
      commands: {
        "demo.shown": () => actions.submitPlan(plan),
        "demo.direct": () => actions.submitPlan(plan).directly(),
      },
      tasks: {
        shown: () => actions.submitPlan(plan),
        direct: async () => actions.submitPlan(plan).directly(),
      },
    }),
    { manifest },
  );

describe("a submitted plan", () => {
  it("asks to run without the preview only when the plugin says so", async () => {
    const plugin = harness();
    expect(await plugin.command("demo.shown")).toEqual({ tag: "submitPlan", val: plan });
    expect(await plugin.command("demo.direct")).toEqual({
      tag: "submitPlan",
      val: { ...plan, direct: true },
    });
  });

  it("is what a task returns too", async () => {
    const plugin = harness();
    expect(await plugin.task("shown", null)).toEqual({ plan });
    expect(await plugin.task("direct", null)).toEqual({ plan: { ...plan, direct: true } });
  });

  it("leaves the plan it was made of as it is", () => {
    const submitted = actions.submitPlan(plan);
    submitted.directly();
    expect(JSON.parse(JSON.stringify(submitted))).toEqual({ tag: "submitPlan", val: plan });
  });
});
