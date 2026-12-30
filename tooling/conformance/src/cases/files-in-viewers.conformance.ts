import { randomUUID } from "node:crypto";
import { mkdir, stat, writeFile } from "node:fs/promises";
import { join } from "node:path";
import { ScreenUpdateSchema } from "@fdash-app/contracts";
import { describe, expect, it } from "vitest";
import { useTestedCore } from "../harness/core.ts";
import { EventClient } from "../harness/events.ts";
import { addPlugin, pluginOf } from "../harness/plugins.ts";
import { change, inMedia, refusal } from "../harness/requests.ts";

const VIEWERS = [
  ["JavaScript", "js", "js-viewer"],
  ["WebAssembly", "wasm", "wasm-viewer"],
] as const;

/** A viewer whose plugin describes a screen: the core opens it with the file the user chose (ADR-0060). */
describe.each(VIEWERS)("a viewer with a screen in %s", { timeout: 60_000 }, (_language, runtime, id) => {
  const core = useTestedCore({
    plugins: true,
    async prepare({ plugins, media }) {
      await addPlugin(plugins, id, runtime, {
        ...{ commands: [], uses: ["screens"], screens: ["shown", "other", "edited"], viewers: ["shown"] },
        editors: ["edited"],
        ...(runtime === "js" ? { code: "tooling/conformance/plugins/screens/server.js" } : {}),
      });
      await writeFile(join(media, "a.txt"), "hello");
      await mkdir(join(media, "folder"));
    },
  });
  const open = (screen: string, opening: object, session: string = randomUUID()) =>
    change(core(), "POST", `/plugins/${id}/screens/${id}.${screen}`, {
      session,
      opening: { locale: "en", ...opening },
    });

  it("is told in the list of plugins with its screen, for every device", async () => {
    const plugin = await pluginOf(core(), id);
    const [viewer, ...others] = plugin?.viewers ?? [];
    expect(others).toEqual([]);
    expect(viewer).toMatchObject({ screen: `${id}.shown`, reads: "text", mobile: true });
    expect(viewer).not.toHaveProperty("page");
  });

  it("is told with its editor apart, whose screen takes a file as a viewer's does", async () => {
    const plugin = await pluginOf(core(), id);
    const [editor, ...others] = plugin?.editors ?? [];
    expect(others).toEqual([]);
    expect(editor).toMatchObject({ screen: `${id}.edited`, reads: "text", mobile: true });
    expect((await open("edited", {})).status).toBe(400);
    expect((await open("edited", { file: { path: inMedia("a.txt"), size: 5 } })).status).toBe(204);
  });

  it("opens with its file as it is, whatever the user interface says of it, and with what it saved", async () => {
    const events = await EventClient.welcomed(core());
    const session = randomUUID();
    const path = inMedia("a.txt");
    const file = { path, size: 999, modifiedAt: 1 };
    const around = {
      before: [],
      after: [{ path: inMedia("b.txt"), displayName: "b.txt" }],
      index: 0,
      count: 2,
    };
    expect((await open("shown", { file, around, state: { line: 3 } }, session)).status).toBe(204);
    const { payload } = await events.next("screen.changed", (event) => event.payload.session === session);
    const [element] = ScreenUpdateSchema.parse(payload.update).elements ?? [];
    const { opening } = JSON.parse(element?.type === "text" ? element.text : "") as { opening: unknown };
    const modifiedAt = Math.floor((await stat(join(core().media, "a.txt"))).mtimeMs);
    expect(opening).toEqual({
      locale: "en",
      around,
      state: { line: 3 },
      file: { path, size: 5, modifiedAt },
    });
    events.close();
  });

  it("opens with a file that is not there and says so, whatever the user interface says of it", async () => {
    const events = await EventClient.welcomed(core());
    for (const path of [inMedia("gone.txt"), { rootId: "elsewhere", segments: ["a.txt"] }]) {
      const session = randomUUID();
      expect((await open("shown", { file: { path, size: 5 } }, session)).status).toBe(204);
      const { payload } = await events.next("screen.changed", (event) => event.payload.session === session);
      const [element] = ScreenUpdateSchema.parse(payload.update).elements ?? [];
      const { opening } = JSON.parse(element?.type === "text" ? element.text : "") as { opening: unknown };
      const problem = { code: "notFound", message: expect.any(String) as string };
      expect(opening).toEqual({ locale: "en", file: { path, problem } });
    }
    events.close();
  });

  it("refuses a folder", async () => {
    const refused = async (path: object, status: number, code: string) =>
      refusal(await open("shown", { file: { path } }), status, code);
    await refused(inMedia("folder"), 400, "VALIDATION_ERROR");
  });

  it("needs a file, and no other screen takes one", async () => {
    await refusal(await open("shown", {}), 400, "VALIDATION_ERROR");
    await refusal(await open("other", { file: { path: inMedia("a.txt") } }), 400, "VALIDATION_ERROR");
  });
});
