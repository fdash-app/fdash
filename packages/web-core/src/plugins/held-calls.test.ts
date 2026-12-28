import { describe, expect, it } from "vitest";
import type { FrameCalls } from "./frame-calls.ts";
import { heldCalls } from "./held-calls.ts";

const PATH = { rootId: "media", segments: ["a.png"] };
const READS = ["listDirectory", "stat", "fileUrl", "textUrl", "neighbours", "rendition", "settings"];
const READS_DATA = ["get", "list"];

/** Calls that write down their names, held until `decide`. */
function page() {
  const done: string[] = [];
  const said =
    <Answer>(name: string, answer: Answer) =>
    async (): Promise<Answer> => {
      done.push(name);
      return answer;
    };
  const ok = { ok: true, value: null } as const;
  const call = (name: string) => said(name, ok);
  const calls: FrameCalls = {
    listDirectory: call("listDirectory"),
    stat: call("stat"),
    fileUrl: call("fileUrl"),
    textUrl: call("textUrl"),
    neighbours: call("neighbours"),
    rendition: call("rendition"),
    settings: call("settings"),
    findJob: said("findJob", "gone"),
    invokeCommand: call("invokeCommand"),
    openPath: call("openPath"),
    showMessage: call("showMessage"),
    showing: call("showing"),
    saveSettings: call("saveSettings"),
    saveState: call("saveState"),
    startTask: call("startTask"),
    cancelTask: call("cancelTask"),
    data: { get: call("get"), list: call("list"), set: call("set"), delete: call("delete") },
  };
  const { promise, resolve } = Promise.withResolvers<boolean>();
  const held = heldCalls(calls, promise);
  const answers = [
    held.listDirectory(PATH, undefined),
    held.stat(PATH),
    held.fileUrl(PATH),
    held.textUrl(PATH),
    held.neighbours(PATH),
    held.rendition(PATH, 512),
    held.settings(),
    held.data.get("a"),
    held.data.list(undefined),
    held.invokeCommand("a.b"),
    held.openPath(PATH),
    held.showMessage("info", "Hello"),
    held.showing(PATH),
    held.saveSettings({}),
    held.saveState(PATH, 1),
    held.startTask({ taskId: "a.t", input: null, title: "T" }),
    held.cancelTask("1"),
    held.data.set("a", 1),
    held.data.delete("a"),
  ];
  return { done, answers, decide: resolve };
}

describe("the calls of a page that may be the wrong one", () => {
  it("lets it read, and does the rest in its order once the page is right", async () => {
    const { done, answers, decide } = page();
    expect(done).toEqual([...READS, ...READS_DATA]);
    done.length = 0;
    decide(true);
    const all = await Promise.all(answers);
    expect(all.every(({ ok }) => ok)).toBe(true);
    expect(done).toEqual([
      ...["invokeCommand", "openPath", "showMessage", "showing", "saveSettings", "saveState"],
      ...["startTask", "cancelTask", "set", "delete"],
    ]);
  });

  it("does nothing for the wrong one", async () => {
    const { done, answers, decide } = page();
    done.length = 0;
    decide(false);
    const all = await Promise.all(answers);
    expect(all.filter(({ ok }) => !ok)).toHaveLength(10);
    expect(done).toEqual([]);
  });
});
