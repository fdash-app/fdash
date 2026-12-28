import type { ScreenUpdate } from "@fdash-app/contracts";

/** Since which drawing a viewer shows the file that it shows now. */
export class ShownFile {
  /** The last call that named a file. */
  #call = 0;
  #since = 0;

  updated({ version, calls = [] }: ScreenUpdate): void {
    // One that comes again after a repeat is about the same step.
    const step = calls.findLast(({ name, id }) => name === "showing" && id > this.#call);
    if (step !== undefined) [this.#call, this.#since] = [step.id, version];
  }

  /** The drawing `seen` was of another file, so what the user began there is not for this one. */
  isAfter(seen: number): boolean {
    return seen < this.#since;
  }
}
