import {
  formatSegmentDisplay,
  fromRuntimePath,
  fromRuntimeSegment,
  type pluginRuntime,
  SCREEN_LIMITS,
  type ScreenAround,
  type ScreenNeighbour,
  type ScreenOpening,
} from "@fdash-app/contracts";
import { errorCodeOf } from "../plugin-error.ts";
import { fileKey, taskPath } from "../task-path.ts";
import type { FakeFiles } from "./fake-files.ts";
import type { Said } from "./test-session.ts";

type VfsPath = pluginRuntime.VfsPath;

/** So many files on each side fdash tells at once. */
const NEAR = SCREEN_LIMITS.neighbours;

const neighbourOf = (path: VfsPath): ScreenNeighbour => {
  const name = path.segments.at(-1);
  return {
    path: fromRuntimePath(path),
    displayName: name === undefined ? path.rootId : formatSegmentDisplay(fromRuntimeSegment(name)),
  };
};

/** The list that the user opened the file of a viewer's screen from, with the file shown now. */
export class ViewerList {
  readonly #files: FakeFiles;
  #shown: VfsPath;
  /** `undefined`: all files of the folder by their names. */
  #list: readonly VfsPath[] | undefined;
  #isAsked = false;
  #place = 0;

  constructor(files: FakeFiles, file: string, list: readonly string[] | undefined) {
    this.#files = files;
    this.#shown = files.path(file);
    this.#list = list?.map((each) => files.path(each));
  }

  get opening(): Pick<ScreenOpening, "file" | "around"> {
    return { file: this.#file(), around: this.#near() };
  }

  #file(): NonNullable<ScreenOpening["file"]> {
    const path = fromRuntimePath(this.#shown);
    let entry: pluginRuntime.Entry;
    try {
      entry = this.#files.stat(this.#shown);
    } catch (error) {
      const code = errorCodeOf(error) ?? "ioError";
      return { path, problem: { code, message: error instanceof Error ? error.message : String(error) } };
    }
    const { size, mtimeMs } = entry;
    return {
      path,
      ...(size === undefined ? {} : { size }),
      ...(mtimeMs === undefined ? {} : { modifiedAt: mtimeMs }),
    };
  }

  /** The screen asked for the files around the shown one. */
  asked(): Said {
    this.#isAsked = true;
    return this.#around();
  }

  /** The screen went on to another file. */
  showing(path: ScreenNeighbour["path"]): readonly Said[] {
    this.#shown = taskPath(path);
    return this.#news();
  }

  /** The user sees other files now. */
  change(list: readonly string[]): readonly Said[] {
    this.#list = list.map((each) => this.#files.path(each));
    return this.#news();
  }

  #news(): readonly Said[] {
    return this.#isAsked ? [this.#around()] : [];
  }

  #around(): Said {
    return { type: "around", path: fromRuntimePath(this.#shown), ...this.#near() };
  }

  #near(): ScreenAround {
    const own = fileKey(this.#shown);
    const list = this.#list ?? this.#folder();
    const at = list.findIndex((each) => fileKey(each) === own);
    if (at >= 0) this.#place = at;
    // A file that left the list keeps its place in it.
    const all = at >= 0 ? list : list.toSpliced(this.#place, 0, this.#shown);
    const index = at >= 0 ? at : Math.min(this.#place, list.length);
    const near = all.map(neighbourOf);
    const [first, last] = [near.at(0), near.at(-1)];
    return {
      before: near.slice(Math.max(0, index - NEAR), index).reverse(),
      after: near.slice(index + 1, index + 1 + NEAR),
      ...(first === undefined ? {} : { first }),
      ...(last === undefined ? {} : { last }),
      index,
      count: near.length,
    };
  }

  #folder(): readonly VfsPath[] {
    const folder = { ...this.#shown, segments: this.#shown.segments.slice(0, -1) };
    const { entries } = this.#files.list(folder, undefined);
    return entries
      .filter(({ kind }) => kind === "file")
      .map(({ name }) => ({ ...folder, segments: [...folder.segments, name] }));
  }
}
