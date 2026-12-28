import type { pluginRuntime } from "@fdash-app/contracts";
import type { OpenScreenFile } from "./open-files.ts";
import type { ScreenContext } from "./screen.ts";

/** Another file that the viewer can show, for `viewer.show`. */
export interface Neighbour {
  readonly path: pluginRuntime.VfsPath;
  readonly displayName: string;
}

/**
 * The files around the one shown, in the list the user opened it from: its order, its filter, and only the files that this viewer
 * opens. It is always how the list is now, and the screen is drawn again when that changes. A file that is gone keeps its place in it.
 */
export interface Around {
  readonly previous: Neighbour | undefined;
  readonly next: Neighbour | undefined;
  readonly first: Neighbour | undefined;
  readonly last: Neighbour | undefined;
  /** The place of the shown file, 1 for the first. */
  readonly position: number | undefined;
  readonly count: number | undefined;
}

/** The files a viewer can go on to. */
export interface FileSteps {
  /** Nothing is known of them until fdash has answered the first call, a moment after the screen was opened. */
  around(): Around;
  /**
   * Shows another file: opens it, closes the one before and names the tab after it. The states of `savedState` are as in the
   * beginning then, as they were about the file before. Draw what the answer says, `file = await viewer.show(next)`. When the file
   * cannot be opened it rejects and everything stays. A second call while one is on its way wins, and the first one rejects with
   * the code `cancelled`, which the user is not told. So that no press is lost, `around()` is about the asked file at once, and a
   * button whose handler calls this first of all is not busy meanwhile.
   */
  show(neighbour: Neighbour): Promise<OpenScreenFile>;
}

/** What fdash gives the screen of a viewer. */
export interface ViewerScreenContext extends Omit<ScreenContext, "files"> {
  /** The file it was opened with. After `viewer.show` that is not the shown one any more. */
  readonly file: OpenScreenFile;
  readonly viewer: FileSteps;
}
