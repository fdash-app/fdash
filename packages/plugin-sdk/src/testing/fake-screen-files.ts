import type { pluginRuntime } from "@fdash-app/contracts";
import { openFile } from "../open-file.ts";
import { pluginError } from "../plugin-error.ts";
import type { ScreenFilesHost } from "../screen/open-files.ts";
import { fileKey } from "../task-path.ts";
import type { FakeFiles } from "./fake-files.ts";
import { decodedText } from "./fake-text.ts";

type VfsPath = pluginRuntime.VfsPath;

/** The files of a fake root as an open screen has them. */
export class FakeScreenFiles implements ScreenFilesHost {
  readonly #files: FakeFiles;
  readonly #mayRead: boolean;
  /** What the screen was told last of each file, as text. */
  readonly #told = new Map<string, string>();
  #endLast: () => void = () => undefined;

  constructor(files: FakeFiles, mayRead: boolean) {
    this.#files = files;
    this.#mayRead = mayRead;
  }

  readonly open: ScreenFilesHost["open"] = (path, told) =>
    openFile(
      {
        bytes: async (offset, length) => this.#read(path, offset, length),
        text: async (chosen) => {
          this.#check();
          const { encoding, utf8 } = decodedText(this.#files.read(path), chosen);
          return { encoding, utf8: once(utf8) };
        },
      },
      told,
    );

  async stat(path: VfsPath): Promise<pluginRuntime.Entry> {
    this.#check();
    const entry = this.#files.stat(path);
    if (entry.kind !== "file") throw pluginError("invalidInput", "Not a file");
    return entry;
  }

  async changes(paths: VfsPath[]): Promise<readonly pluginRuntime.FileChange[]> {
    this.#endLast();
    const keys = new Set(paths.map(fileKey));
    for (const key of [...this.#told.keys()]) if (!keys.has(key)) this.#told.delete(key);
    let isOver = paths.length === 0;
    while (!isOver) {
      const news = await this.#news(paths);
      if (news.length > 0) return news;
      isOver = await new Promise<boolean>((resolve) => {
        const stop = this.#files.listen(() => end(false));
        const end = (isLast: boolean) => {
          stop();
          resolve(isLast);
        };
        this.#endLast = () => end(true);
      });
    }
    return [];
  }

  async #news(paths: readonly VfsPath[]): Promise<pluginRuntime.FileChange[]> {
    const news: pluginRuntime.FileChange[] = [];
    for (const path of paths) {
      const now = await this.stat(path).then(
        (entry) => ({ entry }),
        ({ code, message }: pluginRuntime.PluginError) => ({ problem: { code, message } }),
      );
      const [key, text] = [fileKey(path), JSON.stringify(now)];
      if (this.#told.get(key) === text) continue;
      this.#told.set(key, text);
      news.push({ path, ...now });
    }
    return news;
  }

  async *#read(path: VfsPath, offset?: number, length?: number): AsyncIterable<Uint8Array> {
    this.#check();
    yield* once(this.#files.read(path, offset, length));
  }

  #check(): void {
    if (!this.#mayRead)
      throw pluginError("permissionDenied", "The manifest does not let the plugin read files");
  }
}

async function* once(bytes: Uint8Array): AsyncIterable<Uint8Array> {
  yield bytes;
}
