import type { DesktopClipboardProblem, DesktopClipboardRead, JobLabelDto } from "@fdash-app/contracts";
import type { ClipboardMode, CoreClientError } from "@fdash-app/web-core";

/** What the clipboard tells the shell, which says it. */
export interface ClipboardEvents {
  /** Items went to the clipboard: the selection did its job. */
  /** `onlyHere`: how many of them only fdash can paste. */
  readonly onStored: (mode: ClipboardMode, count: number, onlyHere?: number) => void;
  /** A paste started as a job (its label, which the app renders). */
  readonly onPasted: (label: JobLabelDto) => void;
  readonly onFailed: (error: CoreClientError) => void;
  /** The computer's clipboard could not be read or written. */
  readonly onUnavailable: (problem: DesktopClipboardProblem) => void;
  /** A paste found no files, or a cut that is being pasted already. */
  readonly onNothingToPaste: (reason: "empty" | "pasting") => void;
  /** A paste found files that are no items of fdash, so none was pasted. */
  readonly onNotItems: (counts: Extract<DesktopClipboardRead, { type: "notItems" }>) => void;
}
