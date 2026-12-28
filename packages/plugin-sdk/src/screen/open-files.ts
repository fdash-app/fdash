import { type pluginRuntime, SCREEN_LIMITS } from "@fdash-app/contracts";
import type { OpenFile } from "../open-file.ts";
import { pluginError } from "../plugin-error.ts";
import { fileKey } from "../task-path.ts";
import type { Handled } from "./part.ts";

type VfsPath = pluginRuntime.VfsPath;

/**
 * A file that a screen has open (plugin API 0.6.3). `size`, `modifiedAt` and `problem` say what fdash told last: how it was
 * when it was opened, and with a listener how it is now. `read` and `stream` always read the file as it is then.
 */
export interface OpenScreenFile extends OpenFile {
  /** Milliseconds since 1970. */
  readonly modifiedAt: number | undefined;
  /** Why the file cannot be read now, such as the code `notFound`; it ends by itself when the file is back. */
  readonly problem: pluginRuntime.PluginError | undefined;
  /**
   * Something about the file changed: it grew, another took its place, it vanished or came back. fdash looks about once a
   * second while the user sees the screen; what changed meanwhile is told once, when they see it again.
   */
  onChange(listener: () => Handled): void;
  /** Ends its listeners and its reads. Closing the screen does it too. */
  close(): void;
}

/** What the session has of the files of its host. */
export interface ScreenFilesHost {
  /** The bytes of a file; asks nothing. */
  open<Told extends Pick<OpenFile, "name" | "size">>(path: VfsPath, told: Told): OpenFile & Told;
  stat(path: VfsPath): Promise<pluginRuntime.Entry>;
  /** Waits until one of them changed; a new call ends the one before, which answers none. */
  changes(paths: VfsPath[]): Promise<readonly pluginRuntime.FileChange[]>;
}

interface Open {
  readonly path: VfsPath;
  entry: pluginRuntime.Entry;
  problem: pluginRuntime.PluginError | undefined;
  readonly listeners: (() => Handled)[];
  /** The first news may be what `stat` said already. */
  isNew: boolean;
}

/** The open files of one screen. */
export class OpenFiles {
  readonly #host: ScreenFilesHost;
  readonly #run: (listener: () => Handled) => void;
  readonly #onError: (error: unknown) => void;
  readonly #open = new Set<Open>();
  #round = 0;
  #isAsked = false;
  #isClosed = false;

  /** `run`: calls a listener, whatever it does. */
  constructor(
    host: ScreenFilesHost,
    run: (listener: () => Handled) => void,
    onError: (error: unknown) => void,
  ) {
    this.#host = host;
    this.#run = run;
    this.#onError = onError;
  }

  async open(path: VfsPath): Promise<OpenScreenFile> {
    const open: Open = {
      path,
      entry: await this.#host.stat(path),
      problem: undefined,
      listeners: [],
      isNew: true,
    };
    if (!this.#isClosed) this.#open.add(open);
    const check = () => {
      if (!this.#open.has(open)) throw pluginError("cancelled", "The file is closed");
    };
    const bytes = this.#host.open(path, { name: open.entry.name });
    return {
      name: open.entry.name,
      get size() {
        return open.entry.size;
      },
      get modifiedAt() {
        return open.entry.mtimeMs;
      },
      get problem() {
        return open.problem;
      },
      async read(offset, length) {
        check();
        const read = await bytes.read(offset, length);
        check();
        return read;
      },
      async *stream(range) {
        check();
        for await (const chunk of bytes.stream(range)) {
          check();
          yield chunk;
        }
      },
      onChange: (listener) => {
        check();
        const watched = this.#watched();
        const key = fileKey(path);
        if (!watched.has(key) && watched.size >= SCREEN_LIMITS.watchedFiles)
          throw new Error(`A screen watches at most ${SCREEN_LIMITS.watchedFiles} files at once`);
        if (watched.has(key)) open.isNew = false;
        open.listeners.push(listener);
        this.#watch();
      },
      close: () => {
        this.#open.delete(open);
        if (open.listeners.length > 0) this.#watch();
      },
    };
  }

  close(): void {
    this.#isClosed = true;
    this.#open.clear();
  }

  /** The files with a listener, each once. */
  #watched(): ReadonlyMap<string, VfsPath> {
    const watched = [...this.#open].filter(({ listeners }) => listeners.length > 0);
    return new Map(watched.map(({ path }) => [fileKey(path), path]));
  }

  /** Asks anew once everything of this moment is opened and closed. */
  #watch(): void {
    if (this.#isAsked) return;
    this.#isAsked = true;
    void Promise.resolve().then(async () => {
      this.#isAsked = false;
      this.#round += 1;
      try {
        await this.#ask(this.#round);
      } catch (error) {
        if (!this.#isClosed) this.#onError(error);
      }
    });
  }

  async #ask(round: number): Promise<void> {
    while (round === this.#round && !this.#isClosed) {
      const paths = [...this.#watched().values()];
      // What an ended call still answers is news too: fdash does not say it again.
      for (const change of await this.#host.changes(paths)) this.#changed(change);
      if (paths.length === 0) return;
    }
  }

  #changed({ path, entry, problem }: pluginRuntime.FileChange): void {
    const key = fileKey(path);
    for (const open of [...this.#open]) {
      if (fileKey(open.path) !== key) continue;
      const isKnown =
        entry !== undefined &&
        open.isNew &&
        entry.size === open.entry.size &&
        entry.mtimeMs === open.entry.mtimeMs;
      open.isNew = false;
      open.entry = entry ?? open.entry;
      open.problem = problem;
      if (isKnown) continue;
      for (const listener of open.listeners) this.#run(listener);
    }
  }
}
