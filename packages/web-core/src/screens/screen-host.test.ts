import type { ScreenCall, ScreenOpening, VfsPathDto } from "@fdash-app/contracts";
import { describe, expect, it } from "vitest";
import { answerTo, type ScreenHost } from "./screen-host.ts";
import { ScreenTexts } from "./screen-texts.ts";
import { ShownFile } from "./shown-file.ts";

const pathOf = (...segments: string[]): VfsPathDto => ({ rootId: "media", segments });

/** What the shell was asked for by a screen that was opened so. */
function screenOf(opening: Partial<ScreenOpening>, isRight?: Promise<boolean>) {
  const done: unknown[] = [];
  const host: Partial<ScreenHost> = {
    opening: () => ({ locale: "en", ...opening }),
    whenRight: () => isRight,
    saveState: () => {
      done.push("save");
      return null;
    },
    showing: (path) => void done.push(path.segments.at(-1)),
    tellAround: () => void done.push("around"),
  };
  const screen = { focus: () => true, texts: new ScreenTexts(() => 1, new ShownFile()) };
  const ask = (call: ScreenCall) =>
    answerTo(call, host as ScreenHost, screen, { add: () => Promise.resolve(null) }, () => Promise.resolve());
  return { done, ask };
}

describe("the calls of a viewer's screen", () => {
  it("hear of the files around the shown one and step through its folder", async () => {
    const { done, ask } = screenOf({ file: { path: pathOf("docs", "a.txt") } });
    expect(await ask({ name: "around", id: 1 })).toEqual({ result: null });
    expect(await ask({ name: "showing", id: 2, path: pathOf("docs", "b.txt") })).toEqual({ result: null });
    expect(done).toEqual(["around", "b.txt"]);
  });

  it("are refused for a file of another folder", async () => {
    const { done, ask } = screenOf({ file: { path: pathOf("docs", "a.txt") } });
    for (const path of [pathOf("b.txt"), pathOf("docs", "more", "b.txt"), pathOf("other", "b.txt"), pathOf()])
      expect(await ask({ name: "showing", id: 1, path })).toMatchObject({
        error: { code: "PERMISSION_DENIED" },
      });
    expect(done).toEqual([]);
  });

  it("are refused for a screen that is no viewer", async () => {
    const { done, ask } = screenOf({ files: [] });
    for (const call of [
      { name: "around", id: 1 },
      { name: "showing", id: 2, path: pathOf("docs", "b.txt") },
    ] as const)
      expect(await ask(call)).toMatchObject({ error: { code: "PERMISSION_DENIED" } });
    expect(done).toEqual([]);
  });
});

describe("the calls of a screen that nobody sees yet, as it goes by the name of the file", () => {
  const SAVE: ScreenCall = { name: "saveState", id: 1, state: { line: 1 } };

  it("read at once, and change something only once it is known to be the right one", async () => {
    let settle: (isRight: boolean) => void = () => undefined;
    const isRight = new Promise<boolean>((resolve) => {
      settle = resolve;
    });
    const { done, ask } = screenOf({ file: { path: pathOf("a.txt") } }, isRight);
    const saved = ask(SAVE);
    expect(await ask({ name: "around", id: 2 })).toEqual({ result: null });
    expect(done).toEqual(["around"]);
    settle(true);
    expect(await saved).toEqual({ result: null });
    expect(done).toEqual(["around", "save"]);
  });

  it("change nothing when another viewer gets the file", async () => {
    const { done, ask } = screenOf({}, Promise.resolve(false));
    expect(await ask(SAVE)).toMatchObject({ error: { code: "CONFLICT" } });
    expect(done).toEqual([]);
  });
});
