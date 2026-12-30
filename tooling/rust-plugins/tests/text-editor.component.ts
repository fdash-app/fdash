import { createPluginHarness } from "@fdash-app/plugin-sdk/testing";
import { afterAll, describe, expect, it } from "vitest";
import manifest from "../../../plugins/text-editor/manifest.json" with { type: "json" };
import viewer from "../../../plugins/text-viewer/manifest.json" with { type: "json" };
import { componentPlugin } from "./component-plugin.ts";
import { endProcesses } from "./server-process.ts";

const plugin = componentPlugin("text-editor");
afterAll(endProcesses);

const harness = () => createPluginHarness(plugin, { manifest });

describe("text editor plugin", () => {
  it("asks for the name of a new entry, without one to begin with", async () => {
    const h = harness();
    const action = await h.command("text-editor.new", { cwd: h.path("docs") });
    if (action.tag !== "openForm") throw new Error(action.tag);
    expect(action.val.initialValues).toBeUndefined();
    expect(action.val.schema).toMatchObject({
      properties: {
        name: {
          type: "string",
          title: "Name",
          format: "entryName",
        },
      },
    });
  });

  it("plans the empty file of that name, at once, never over another, and to be shown", async () => {
    const h = harness();
    const action = await h.command("text-editor.new", { cwd: h.path("docs"), formValues: { name: "a b" } });
    expect(action).toEqual({
      tag: "submitPlan",
      val: {
        title: 'Create file "a b"',
        operations: [
          { tag: "writeFile", val: { path: h.path("docs/a b"), content: { tag: "text", val: "" } } },
        ],
        conflictPolicy: "skip",
        direct: true,
        shows: h.path("docs/a b"),
      },
    });
  });
  it("edits the files that the text viewer shows, no others", () => {
    const files = ({ fileTypes, extensions, mimeTypes }: (typeof manifest.contributes.editors)[number]) => ({
      fileTypes,
      extensions,
      mimeTypes,
    });
    expect(manifest.contributes.editors.map(files)).toEqual(viewer.contributes.viewers.map(files));
  });
});
