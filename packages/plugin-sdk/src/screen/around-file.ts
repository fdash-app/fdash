import type { ScreenAround, ScreenNeighbour } from "@fdash-app/contracts";
import { fileKey, taskPath } from "../task-path.ts";
import type { Around, Neighbour } from "./viewer-screen.ts";

/** What fdash tells of the files around the one at `path`. */
export type HeardAround = ScreenAround & { readonly path: ScreenNeighbour["path"] };

const neighbourOf = ({ path, displayName }: ScreenNeighbour): Neighbour => ({
  path: taskPath(path),
  displayName,
});

const isFile =
  ({ path }: Neighbour) =>
  (other: Neighbour): boolean =>
    fileKey(other.path) === fileKey(path);

/**
 * What the screen knows of the files around the shown one. fdash tells some on both sides, so that after a step the next ones are
 * known at once, before it has answered.
 */
export class AroundFile implements Around {
  #shown: Neighbour;
  /** The nearest first. */
  #before: readonly Neighbour[] = [];
  #after: readonly Neighbour[] = [];
  #index: number | undefined;
  first: Neighbour | undefined;
  last: Neighbour | undefined;
  count: number | undefined;

  constructor(shown: Neighbour) {
    this.#shown = shown;
  }

  get previous(): Neighbour | undefined {
    return this.#before[0];
  }

  get next(): Neighbour | undefined {
    return this.#after[0];
  }

  get position(): number | undefined {
    return this.#index === undefined ? undefined : this.#index + 1;
  }

  heard(message: HeardAround): void {
    // It was sent before fdash heard of the last step.
    if (fileKey(taskPath(message.path)) !== fileKey(this.#shown.path)) return;
    this.#before = message.before.map(neighbourOf);
    this.#after = message.after.map(neighbourOf);
    this.first = message.first && neighbourOf(message.first);
    this.last = message.last && neighbourOf(message.last);
    this.#index = message.index;
    this.count = message.count;
  }

  /** The screen shows this one now. */
  step(to: Neighbour): void {
    if (isFile(to)(this.#shown)) return;
    const [before, after, at] = [this.#before, this.#after, this.#index ?? 0];
    const back = before.findIndex(isFile(to));
    const on = after.findIndex(isFile(to));
    let index: number | undefined;
    if (on >= 0) {
      this.#before = [...after.slice(0, on).reverse(), this.#shown, ...before];
      this.#after = after.slice(on + 1);
      index = at + on + 1;
    } else if (back >= 0) {
      this.#before = before.slice(back + 1);
      this.#after = [...before.slice(0, back).reverse(), this.#shown, ...after];
      index = at - back - 1;
    } else {
      this.#before = [];
      this.#after = [];
      if (this.first !== undefined && isFile(to)(this.first)) index = 0;
      else if (this.last !== undefined && isFile(to)(this.last) && this.count !== undefined)
        index = this.count - 1;
    }
    this.#index = this.#index === undefined ? undefined : index;
    this.#shown = to;
  }
}
