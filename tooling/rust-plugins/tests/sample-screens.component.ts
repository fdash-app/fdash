import { readdirSync, readFileSync } from "node:fs";
import type {
  PluginModule,
  pluginRuntime,
  ScreenElement,
  ScreenMessage,
  ScreenUpdate,
} from "@fdash-app/contracts";
import { afterAll, describe, expect, it } from "vitest";
import { componentPlugin } from "./component-plugin.ts";
import { endProcesses } from "./server-process.ts";
import { caller, fakeHost, path } from "./support/fake-host.ts";

/**
 * The sample screens of the SDK for Rust as a built component, in the core's executable. Every step of the shared sessions is
 * replayed by the tests of the SDK, which know no component; here each screen opens, and one is used until it is closed.
 */
interface Session {
  readonly opening: object;
  readonly kv?: Readonly<Record<string, unknown>>;
  readonly steps: readonly { readonly updates: readonly ScreenUpdate[] }[];
}
type Host = Parameters<PluginModule["create"]>[0];

const SESSIONS = new URL("../../../packages/contracts/screens/sessions/", import.meta.url);
const NAMES = readdirSync(SESSIONS).map((file) => file.replace(".json", ""));
const MEMORY_MIB = 2;

const sessionOf = (name: string) =>
  JSON.parse(readFileSync(new URL(`${name}.json`, SESSIONS), "utf8")) as Session;

/** An opened screen and what it told so far. */
function open(name: string, { opening, kv = {} }: Pick<Session, "opening" | "kv">, files = fakeHost()) {
  const stored = new Map(Object.entries(kv));
  const elements = new Map<string, ScreenElement>();
  const queue: object[] = [];
  let version = 0;
  let sent = 0;
  let isClosed = false;
  let heard = () => undefined;
  let told = () => undefined;
  const host = {
    ...files.host,
    log: { write: () => undefined },
    kv: {
      get: async (_call: number, _scope: string, key: string) => stored.get(key) ?? null,
      set: async (_call: number, _scope: string, key: string, value: unknown) => void stored.set(key, value),
    },
    screen: {
      next: async (_call: number, waitMs?: number) => {
        if (queue.length === 0 && !isClosed)
          await new Promise<void>((resolve) => {
            heard = () => void resolve();
            if (waitMs !== undefined) setTimeout(resolve, waitMs);
          });
        if (isClosed) throw Object.assign(new Error("Closed"), { code: "cancelled" });
        return queue.splice(0);
      },
      update: (_call: number, update: ScreenUpdate) => {
        version = update.version;
        if (update.whole) elements.clear();
        for (const element of update.elements ?? []) elements.set(element.id, element);
        for (const id of update.removed ?? []) elements.delete(id);
        told();
      },
    },
  } as unknown as Host;
  const { screens } = componentPlugin("sample-screens", MEMORY_MIB).create(host, {} as never);
  const request = { screenId: `sample-screens.${name}`, opening } as never;
  const ended = Promise.resolve(screens?.run({ id: 1, caller }, request));
  const until = async <T>(look: () => T | undefined): Promise<T> => {
    for (;;) {
      const found = look();
      if (found !== undefined) return found;
      const next = new Promise<void>((resolve) => {
        told = () => void resolve();
      });
      await Promise.race([next, ended.then(() => Promise.reject(new Error("The screen has ended")))]);
    }
  };
  const find = (label: string) => {
    const found = [...elements.values()].find((one) => "label" in one && one.label === label);
    if (found === undefined) throw new Error(`Nothing is called '${label}'`);
    return found;
  };
  return {
    elements,
    stored,
    ended,
    until,
    find,
    say: (message: Omit<ScreenMessage, "n" | "seen">) => {
      queue.push({ n: ++sent, seen: version, ...message });
      heard();
    },
    close: () => {
      isClosed = true;
      heard();
    },
  };
}

/** What stands in an element without its id, which is another one in each SDK, and those it holds. */
const said = (elements: Iterable<ScreenElement>) =>
  Array.from(elements, (element) => {
    const texts = ["type", "label", "title", "text", "value", "rowCount"] as const;
    return JSON.stringify(texts.map((name) => (element as Partial<Record<string, unknown>>)[name] ?? null));
  }).sort();

afterAll(endProcesses);

describe("the sample screens in Rust", { timeout: 60_000 }, () => {
  it.each(NAMES)("%s opens as in TypeScript", async (name) => {
    const session = sessionOf(name);
    const first = session.steps[0]?.updates[0]?.elements ?? [];
    const screen = open(name, session);
    await screen.until(() => screen.elements.get("root"));
    expect(said(screen.elements.values())).toEqual(said(first));
    screen.close();
    await screen.ended;
  });

  it("stores what was typed, and ends when it is closed", async () => {
    const screen = open("greeting", sessionOf("greeting"));
    await screen.until(() => screen.elements.get("root"));
    screen.say({ type: "change", id: screen.find("Your name").id, value: "Grace" } as never);
    screen.say({ type: "press", id: screen.find("Save").id } as never);
    await screen.until(() => (screen.stored.get("name") === "Grace" ? true : undefined));
    await screen.until(() => ("busy" in screen.find("Save") ? undefined : true));
    screen.close();
    await screen.ended;
  });

  it("shows the end of a file as it is now, and says when it is gone", async () => {
    const files = fakeHost({ "a.log": Buffer.from("x".repeat(3000) + "first") });
    const asked: number[] = [];
    let tell: (changes: pluginRuntime.FileChange[]) => void = () => undefined;
    Object.assign(files.host.files, {
      changes: (_call: number, paths: readonly unknown[]) => {
        asked.push(paths.length);
        return new Promise<pluginRuntime.FileChange[]>((resolve) => {
          tell = resolve;
        });
      },
    });
    const marked = [{ path: { rootId: "media", segments: ["a.log"] }, displayName: "a.log", kind: "file" }];
    const screen = open("file-end", { opening: { locale: "en", files: marked } }, files);
    const shown = (end: string) =>
      screen.until(() =>
        [...screen.elements.values()].find((one) => one.type === "text" && one.text.endsWith(end)),
      );
    expect(await shown("first")).toMatchObject({ text: `${"x".repeat(1995)}first` });
    const name = { tag: "text", val: "a.log" } as const;
    files.tree.set("text:a.log", Buffer.from("second"));
    tell([{ path: path("a.log"), entry: { name, kind: "file", size: 6, mtimeMs: 1 } }]);
    expect(await shown("second")).toMatchObject({ text: "second" });
    tell([{ path: path("a.log"), problem: { code: "notFound", message: "It is gone" } }]);
    expect(await shown("gone")).toMatchObject({ text: "It is gone" });
    // One question after each answer.
    expect(asked).toEqual([1, 1, 1]);
    screen.close();
    await screen.ended;
  });

  it("shows the file of a viewer without a question, and steps to the next one", async () => {
    const files = fakeHost({ "a.txt": Buffer.from("one"), "b.txt": Buffer.from("second") });
    const looked: string[] = [];
    const { stat } = files.host.files;
    Object.assign(files.host.files, {
      stat: (call: number, of: pluginRuntime.VfsPath) => {
        looked.push(of.segments.at(-1)?.val ?? "");
        return stat(call, of);
      },
      changes: () => new Promise(() => undefined),
    });
    const neighbour = (name: string) => ({
      path: { rootId: "media", segments: [name] },
      displayName: name,
    });
    const around = { before: [], after: [neighbour("b.txt")], index: 0, count: 2 };
    const file = { path: neighbour("a.txt").path, size: 3, modifiedAt: 0 };
    const screen = open("facts", { opening: { locale: "en", file, around } }, files);
    const shown = (text: string) =>
      screen.until(() =>
        [...screen.elements.values()].find((one) => one.type === "text" && one.text === text),
      );
    await shown("It begins with: one");
    await shown("File 1 of 2");
    expect(looked).toEqual([]);
    screen.say({ type: "press", id: screen.find("Next").id } as never);
    await shown("It begins with: second");
    await shown("File 2 of 2");
    await shown("b.txt, 6 bytes");
    expect(looked).toEqual(["b.txt"]);
    expect(screen.find("Next")).toMatchObject({ disabled: true, repeats: true });
    screen.close();
    await screen.ended;
  });

  it("refuses a screen it does not have", async () => {
    await expect(open("other", { opening: { locale: "en" } }).ended).rejects.toMatchObject({
      message: "Unknown screen 'sample-screens.other'",
    });
  });
});
