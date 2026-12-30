import { mkdir, readdir, readFile, writeFile } from "node:fs/promises";
import { join } from "node:path";
import { PluginCommandResultSchema, type VfsPathDto } from "@fdash-app/contracts";
import { describe, expect, it } from "vitest";
import { addBuiltinPlugin } from "../harness/builtin-plugin.ts";
import { useTestedCore } from "../harness/core.ts";
import { runCommand } from "../harness/plugins.ts";
import { change, inMedia, makePlan, refusal, stopped, succeeded } from "../harness/requests.ts";

const COMMAND = "text-editor.new";

/**
 * "New text file" of the plugin that comes with fdash, and with it the two things any plugin gets: a form field that
 * names a new entry (`format: entryName`) and `shows` of a plan.
 */
describe("a new text file", { timeout: 60_000 }, () => {
  const core = useTestedCore({
    plugins: true,
    shipped: true,
    roots: [{ id: "media" }, { id: "films", readOnly: true }],
    async prepare({ plugins, media }) {
      await addBuiltinPlugin(plugins, "text-editor");
      await writeFile(join(media, "taken.txt"), "old");
      await mkdir(join(media, "folder"));
    },
  });

  const form = async (cwd: VfsPathDto = inMedia()) =>
    (await runCommand(core(), "form", COMMAND, [], cwd)).form;
  const answer = (id: string, name: string) =>
    change(core(), "POST", `/plugins/text-editor/forms/${id}`, { values: { name } });
  const result = async (response: Response) => {
    const text = await response.text();
    expect(response.status, text).toBe(200);
    return PluginCommandResultSchema.parse(JSON.parse(text));
  };
  const problems = async (response: Response) =>
    (await refusal(response, 400, "VALIDATION_ERROR")).details?.problems;

  it("asks for one name, empty, and says where the entry goes", async () => {
    const shown = await form(inMedia("folder"));
    expect(shown).toMatchObject({
      title: "New text file",
      values: {},
      newEntries: { folder: inMedia("folder"), fields: ["name"] },
    });
  });

  it("refuses a name that is taken or is none, and the form waits on", async () => {
    const { id } = await form();
    for (const name of ["taken.txt", "folder"])
      expect(await problems(await answer(id, name))).toEqual([
        { key: "name", message: "An entry with this name exists" },
      ]);
    for (const name of ["..", ".", "a/b", "   ", "a\0b"])
      expect(await problems(await answer(id, name)), name).toEqual([
        { key: "name", message: "Not a valid name" },
      ]);
    expect(await problems(await answer(id, ""))).toEqual([{ key: "name", message: "Required" }]);
    expect(await readFile(join(core().media, "taken.txt"), "utf8")).toBe("old");
  });

  it.each(["notes", ".env", "Příliš žluťoučký kůň.md", "e\u0301 \u{1f600} %41"])(
    "makes %s at once, empty, under exactly this name, and names it to show",
    async (name) => {
      const made = await result(await answer((await form(inMedia("folder"))).id, name));
      if (made.type !== "task") throw new Error(`The answer is '${made.type}'`);
      expect(made.job.plan?.shows).toEqual(inMedia("folder", name));
      succeeded(await stopped(core(), made.job.id));
      expect(await readdir(join(core().media, "folder"))).toContain(name);
      expect((await readFile(join(core().media, "folder", name))).length).toBe(0);
    },
  );

  it("is previewed once the owner took the permission back, and runs from there", async () => {
    const switchTo = (changes: string) => change(core(), "PUT", "/plugins/text-editor/changes", { changes });
    expect((await switchTo("preview")).status).toBe(200);
    const made = await result(await answer((await form()).id, "asked.txt"));
    if (made.type !== "plan") throw new Error(`The answer is '${made.type}'`);
    expect(made.plan.shows).toEqual(inMedia("asked.txt"));
    expect(await readdir(core().media)).not.toContain("asked.txt");
    const response = await change(core(), "POST", "/jobs", { planId: made.plan.id });
    const job = (await response.json()) as { readonly id: string };
    const done = await stopped(core(), job.id);
    succeeded(done);
    expect(done.plan?.shows).toEqual(inMedia("asked.txt"));
    expect(await readFile(join(core().media, "asked.txt"), "utf8")).toBe("");
    expect((await switchTo("direct")).status).toBe(200);
  });

  it("leaves a file that came in between as it is", async () => {
    await change(core(), "PUT", "/plugins/text-editor/changes", { changes: "preview" });
    const made = await result(await answer((await form()).id, "raced.txt"));
    if (made.type !== "plan") throw new Error(`The answer is '${made.type}'`);
    await writeFile(join(core().media, "raced.txt"), "theirs");
    const response = await change(core(), "POST", "/jobs", { planId: made.plan.id });
    const done = await stopped(core(), ((await response.json()) as { readonly id: string }).id);
    succeeded(done);
    expect(done).toMatchObject({ result: { itemsSkipped: 1 }, plan: { shows: inMedia("raced.txt") } });
    expect(await readFile(join(core().media, "raced.txt"), "utf8")).toBe("theirs");
  });

  it("cannot make a file in a read-only place", async () => {
    const { id } = await form({ rootId: "films", segments: [] });
    const error = await refusal(await answer(id, "new.txt"), 400, "VALIDATION_ERROR");
    expect(error.details?.issues).toMatchObject([{ code: "ROOT_READ_ONLY" }]);
  });

  it("names the new folder to show in the same way", async () => {
    const plan = await makePlan(core(), "mkdir", { parent: inMedia(), name: "shown" });
    expect(plan.shows).toEqual(inMedia("shown"));
  });
});
