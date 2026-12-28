import {
  formatSegmentDisplay,
  fromRuntimePath,
  fromRuntimeSegment,
  type pluginRuntime,
  SCREEN_LIMITS,
} from "@fdash-app/contracts";
import { type OpenFile, textBytesOf, withText } from "../open-file.ts";
import { errorCodeOf, pluginError } from "../plugin-error.ts";
import { fileKey } from "../task-path.ts";
import { messageOf } from "./handler-runs.ts";
import { OvertakenError } from "./overtaken-error.ts";
import type { Handled } from "./part.ts";

type VfsPath = pluginRuntime.VfsPath;

/**
 * A file that a screen has open (plugin API 0.6.3). `size`, `modifiedAt` and `problem` say what fdash told last: how it was
 * when it was opened, and with a listener how it is now. `read` and `stream` always read the file as it is then.
 */
export interface OpenScreenFile extends OpenFile {
  readonly path: VfsPath;
  /** The name as text, which a name that is no valid UTF-8 has too. */
  readonly displayName: string;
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
  /** A viewer went on to another file, so nobody has to hear why its reads ended. */
  isOvertaken: boolean;
}

interface FileState extends Pick<Open, "problem"> {
  /** Not known of a file that was missing from the beginning. */
  readonly entry: pluginRuntime.Entry | undefined;
}

/** Whether the author sees the same. */
const isSame = (one: FileState, other: FileState): boolean =>
  one.entry?.size === other.entry?.size &&
  one.entry?.mtimeMs === other.entry?.mtimeMs &&
  one.problem?.code === other.problem?.code;

/** The open files of one screen. */
export class OpenFiles {
  readonly #host: ScreenFilesHost;
  readonly #run: (listener: () => Handled) => void;
  readonly #onError: (error: unknown) => void;
  readonly #open = new Set<Open>();
  readonly #byFile = new WeakMap<OpenScreenFile, Open>();
  /** The files that fdash is asked about: since which round without a break, and what it told last since then. */
  readonly #asked = new Map<string, { readonly since: number; told?: FileState }>();
  /** The files that fdash has to tell again, as somebody opened one as it is not told. */
  readonly #anew = new Set<string>();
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
    return this.known(path, await this.#host.stat(path));
  }

  /** A file that cannot be opened is open too, and has the reason as its `problem`. */
  async openAnyway(path: VfsPath): Promise<OpenScreenFile> {
    try {
      return await this.open(path);
    } catch (error) {
      const name = path.segments.at(-1) ?? { tag: "text", val: path.rootId };
      const entry = { name, kind: "file", size: undefined, mtimeMs: undefined } as const;
      return this.known(path, entry, { code: errorCodeOf(error) ?? "ioError", message: messageOf(error) });
    }
  }

  /** Opens a file of which fdash told already how it is. */
  known(path: VfsPath, entry: pluginRuntime.Entry, problem?: pluginRuntime.PluginError): OpenScreenFile {
    const open: Open = { path, entry, problem, listeners: [], isOvertaken: false };
    if (!this.#isClosed) this.#open.add(open);
    const check = () => {
      if (this.#open.has(open)) return;
      const problem = "The file is closed";
      throw open.isOvertaken ? new OvertakenError(problem) : pluginError("cancelled", problem);
    };
    const { name } = entry;
    const bytes = this.#host.open(path, { name });
    async function* whileOpen(chunks: AsyncIterable<Uint8Array>) {
      for await (const chunk of chunks) {
        check();
        yield chunk;
      }
    }
    const opened: OpenScreenFile = {
      name,
      path,
      displayName: formatSegmentDisplay(fromRuntimeSegment(name)),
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
        yield* whileOpen(bytes.stream(range));
      },
      onChange: (listener) => {
        check();
        const watched = this.#watched();
        const key = fileKey(path);
        if (!watched.has(key) && watched.size >= SCREEN_LIMITS.watchedFiles)
          throw new Error(`A screen watches at most ${SCREEN_LIMITS.watchedFiles} files at once`);
        const told = this.#asked.get(key)?.told;
        // fdash is silent while the file is as it told last, whichever of the two is the newer one.
        if (told !== undefined && !isSame(told, open)) this.#anew.add(key);
        open.listeners.push(listener);
        this.#watch();
      },
      close: () => {
        this.#open.delete(open);
        if (open.listeners.length > 0) this.#watch();
      },
    };
    const text = async (chosen?: pluginRuntime.TextEncoding) => {
      check();
      const { encoding, utf8 } = await textBytesOf(bytes, chosen);
      return { encoding, utf8: whileOpen(utf8) };
    };
    const file = withText(opened, text, () => ({
      from: "file",
      path: fromRuntimePath(path),
      ...(this.#open.has(open) ? {} : { closed: true }),
    }));
    this.#byFile.set(file, open);
    return file;
  }

  /** Closes a file, as the viewer went on to another. */
  overtake(file: OpenScreenFile): void {
    const open = this.#byFile.get(file);
    if (open !== undefined) open.isOvertaken = true;
    file.close();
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
      try {
        this.#forget();
        this.#round += 1;
        await this.#ask(this.#round);
      } catch (error) {
        if (!this.#isClosed) this.#onError(error);
      }
    });
  }

  /** Asks without the files that are to be told again; the question after it brings them back. */
  #forget(): void {
    if (this.#anew.size === 0) return;
    this.#round += 1;
    const others = [...this.#watched()].filter(([key]) => !this.#anew.has(key));
    for (const key of this.#anew) this.#asked.delete(key);
    this.#anew.clear();
    // What is wrong with it is wrong with the next one too, which says it.
    this.#take(
      others.map(([, path]) => path),
      this.#round,
    ).catch(() => undefined);
  }

  async #ask(round: number): Promise<void> {
    while (round === this.#round && !this.#isClosed) {
      const watched = this.#watched();
      const paths = [...watched.values()];
      // fdash forgets them too, and tells how they are when they are watched again.
      for (const key of this.#asked.keys()) if (!watched.has(key)) this.#asked.delete(key);
      for (const key of watched.keys()) if (!this.#asked.has(key)) this.#asked.set(key, { since: round });
      await this.#take(paths, round);
      if (paths.length === 0) return;
    }
  }

  /** What an ended question still answers is news too: fdash does not say it again. */
  async #take(paths: VfsPath[], round: number): Promise<void> {
    for (const change of await this.#host.changes(paths)) this.#changed(change, round);
  }

  #changed({ path, entry, problem }: pluginRuntime.FileChange, round: number): void {
    const key = fileKey(path);
    const asked = this.#asked.get(key);
    const known = asked !== undefined && asked.since <= round ? asked : undefined;
    const told = known?.told;
    for (const open of [...this.#open]) {
      if (fileKey(open.path) !== key) continue;
      const now = { entry: entry ?? open.entry, problem };
      // Told anew though it looks the same: another file took its place.
      const isReplaced = told !== undefined && isSame(told, { ...now, entry: entry ?? told.entry });
      const isKnown = isSame(open, now) && !isReplaced;
      open.entry = now.entry;
      open.problem = problem;
      if (isKnown) continue;
      // One of them may close the file, which ends the others.
      for (const listener of [...open.listeners]) if (this.#open.has(open)) this.#run(listener);
    }
    if (known !== undefined) known.told = { entry: entry ?? told?.entry, problem };
  }
}
