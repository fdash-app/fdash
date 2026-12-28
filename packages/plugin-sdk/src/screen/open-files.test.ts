import type { pluginRuntime } from "@fdash-app/contracts";
import { describe, expect, it } from "vitest";
import { fileKey } from "../task-path.ts";
import { OpenFiles, type OpenScreenFile, type ScreenFilesHost } from "./open-files.ts";

type VfsPath = pluginRuntime.VfsPath;
type Told = string;

const pathOf = (name: string): VfsPath => ({
  rootId: "test",
  mounts: [],
  segments: [{ tag: "text", val: name }],
});
const entryOf = (name: string, size: number, mtimeMs: number): pluginRuntime.Entry => ({
  name: { tag: "text", val: name },
  kind: "file",
  size,
  mtimeMs,
});
const turns = async (count: number): Promise<void> => {
  for (let turn = 0; turn < count; turn += 1) await Promise.resolve();
};

/** Numbers that are the same in every run (xorshift). */
function numbers(seed: number): (below: number) => number {
  let state = (seed * 2_654_435_761) >>> 0;
  return (below) => {
    state ^= state << 13;
    state ^= state >>> 17;
    state ^= state << 5;
    return (state >>> 0) % below;
  };
}

/** A disk whose answers take some turns, asked as the core asks one: it tells what differs from what it told last. */
class Disk {
  readonly entries = new Map<string, pluginRuntime.Entry>();
  readonly #random: (below: number) => number;
  readonly #told = new Map<string, Told>();
  #asked = 0;
  #waiting: (() => void)[] = [];

  constructor(random: (below: number) => number) {
    this.#random = random;
  }

  wake(): void {
    for (const wake of this.#waiting.splice(0)) wake();
  }

  readonly host: ScreenFilesHost = {
    open: (_path, told) => ({
      ...told,
      read: async () => new Uint8Array(),
      async *stream() {
        // The model reads no content.
      },
    }),
    stat: async (path) => {
      await turns(this.#random(4));
      const entry = this.entries.get(fileKey(path));
      if (entry === undefined) throw Object.assign(new Error("gone"), { code: "notFound" });
      return entry;
    },
    changes: (paths) => this.#changes(paths),
  };

  async #changes(paths: readonly VfsPath[]): Promise<readonly pluginRuntime.FileChange[]> {
    // The core takes the questions in their order.
    this.#asked += 1;
    const own = this.#asked;
    this.wake();
    const keys = paths.map(fileKey);
    for (const key of this.#told.keys()) if (!keys.includes(key)) this.#told.delete(key);
    await turns(this.#random(3));
    while (paths.length > 0 && own === this.#asked) {
      const found: { path: VfsPath; entry: pluginRuntime.Entry | undefined }[] = [];
      for (const path of paths) {
        await turns(this.#random(2));
        found.push({ path, entry: this.entries.get(fileKey(path)) });
      }
      if (own !== this.#asked) break;
      const news = found.filter(({ path, entry }) => {
        const [key, text] = [fileKey(path), JSON.stringify(entry ?? null)];
        if (this.#told.get(key) === text) return false;
        this.#told.set(key, text);
        return true;
      });
      if (news.length > 0)
        return news.map(({ path, entry }) =>
          entry === undefined ? { path, problem: { code: "notFound", message: "gone" } } : { path, entry },
        );
      await new Promise<void>((resolve) => this.#waiting.push(resolve));
    }
    return [];
  }
}

const seen = (file: OpenScreenFile) => JSON.stringify([file.size, file.modifiedAt, file.problem?.code]);

describe("the open files of a screen", () => {
  it("say in the end how the files are, and call a listener only with something new", async () => {
    for (let seed = 1; seed <= 1_000; seed += 1) {
      const random = numbers(seed);
      const disk = new Disk(random);
      const names = ["a", "b"];
      const keyOf = (name: string) => fileKey(pathOf(name));
      for (const name of names) disk.entries.set(keyOf(name), entryOf(name, 0, 0));
      const files = new OpenFiles(
        disk.host,
        (listener) => void listener(),
        (error) => expect.unreachable(String(error)),
      );
      const opens: { readonly file: OpenScreenFile; readonly name: string; isOpen: boolean; last: string }[] =
        [];
      const open = async (name: string) => {
        const file = await files.open(pathOf(name)).catch(() => undefined);
        if (file === undefined) return;
        const own = { file, name, isOpen: true, last: seen(file) };
        opens.push(own);
        await turns(random(9));
        if (!own.isOpen) return;
        own.last = seen(file);
        file.onChange(() => {
          const now = seen(file);
          expect(now, `seed ${seed}`).not.toBe(own.last);
          own.last = now;
        });
      };
      for (let step = 1; step <= 60; step += 1) {
        const name = names[random(2)] ?? "a";
        const what = random(6);
        if (what <= 1) {
          if (random(4) === 0) disk.entries.delete(keyOf(name));
          else disk.entries.set(keyOf(name), entryOf(name, random(5), step));
          disk.wake();
        } else if (what === 2) void open(name);
        else if (what === 3) {
          const chosen = opens[random(opens.length || 1)];
          if (chosen?.isOpen === true) {
            chosen.isOpen = false;
            chosen.file.close();
          }
        } else await turns(random(12));
      }
      for (let look = 0; look < 5; look += 1) {
        await turns(100);
        disk.wake();
      }
      await turns(100);
      for (const { file, name, isOpen, last } of opens) {
        if (!isOpen) continue;
        const entry = disk.entries.get(keyOf(name));
        if (entry === undefined) expect(file.problem?.code, `seed ${seed}`).toBe("notFound");
        else expect(seen(file), `seed ${seed}`).toBe(JSON.stringify([entry.size, entry.mtimeMs, undefined]));
        expect(last, `seed ${seed}`).toBe(seen(file));
      }
      files.close();
    }
  });

  it("tell of another file in the place of one with the same size and time", async () => {
    const news: pluginRuntime.FileChange[][] = [[{ path: pathOf("a"), entry: entryOf("a", 1, 1) }]];
    const host: ScreenFilesHost = {
      open: (_path, told) => told as never,
      stat: async () => entryOf("a", 1, 1),
      changes: async () => news.shift() ?? new Promise(() => undefined),
    };
    const files = new OpenFiles(
      host,
      (listener) => void listener(),
      () => undefined,
    );
    let heard = 0;
    const file = await files.open(pathOf("a"));
    news.push([{ path: pathOf("a"), entry: entryOf("a", 1, 1) }]);
    file.onChange(() => {
      heard += 1;
    });
    await turns(20);
    expect(heard).toBe(1);
  });

  it("say the same when opened twice, and closing one in a listener ends its other listeners", async () => {
    const news: pluginRuntime.FileChange[][] = [[{ path: pathOf("a"), entry: entryOf("a", 5, 2) }]];
    const host: ScreenFilesHost = {
      open: (_path, told) => told as never,
      stat: async () => entryOf("a", 1, 1),
      changes: async () => news.shift() ?? new Promise(() => undefined),
    };
    const files = new OpenFiles(
      host,
      (listener) => void listener(),
      () => undefined,
    );
    const file = await files.open(pathOf("a"));
    const other = await files.open(pathOf("a"));
    const heard: string[] = [];
    for (const name of ["one", "two"])
      file.onChange(() => {
        heard.push(name);
        file.close();
      });
    await turns(20);
    expect(other.size).toBe(5);
    expect(heard).toEqual(["one"]);
  });
});
