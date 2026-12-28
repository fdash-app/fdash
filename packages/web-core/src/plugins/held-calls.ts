import type { ErrorBody } from "@fdash-app/contracts";
import type { FrameCallResult, FrameCalls } from "./frame-calls.ts";

/** What a page or a screen gets whose file belongs to another viewer; it is on its way out. */
export const WRONG_VIEWER: ErrorBody = { code: "CONFLICT", message: "The file is shown by another viewer" };

/**
 * The calls of a page that nobody sees yet, as it may be the wrong one for its file (ADR-0034). It may read, so that it is
 * ready when it is seen; what changes something or is told to the user waits until the page `isRight`, and is never done
 * when it is not. A new call has to be put into one of the two groups here, or this does not compile.
 */
export function heldCalls(calls: FrameCalls, isRight: Promise<boolean>): FrameCalls {
  const held =
    <Given extends readonly unknown[]>(act: (...given: Given) => Promise<FrameCallResult>) =>
    async (...given: Given): Promise<FrameCallResult> =>
      (await isRight) ? act(...given) : { ok: false, error: WRONG_VIEWER };
  return {
    // It reads.
    listDirectory: (path, cursor) => calls.listDirectory(path, cursor),
    stat: (path) => calls.stat(path),
    fileUrl: (path) => calls.fileUrl(path),
    textUrl: (path) => calls.textUrl(path),
    neighbours: (path) => calls.neighbours(path),
    rendition: (path, edge, facts) => calls.rendition(path, edge, facts),
    settings: () => calls.settings(),
    findJob: (jobId) => calls.findJob(jobId),
    // It changes something, or the user hears of it.
    invokeCommand: held((commandId: string) => calls.invokeCommand(commandId)),
    openPath: held((path) => calls.openPath(path)),
    showMessage: held((level, text) => calls.showMessage(level, text)),
    showing: held((path) => calls.showing(path)),
    saveSettings: held((values) => calls.saveSettings(values)),
    saveState: held((path, state) => calls.saveState(path, state)),
    startTask: held((task) => calls.startTask(task)),
    cancelTask: held((jobId) => calls.cancelTask(jobId)),
    data: {
      get: (key) => calls.data.get(key),
      list: (prefix) => calls.data.list(prefix),
      set: held((key, value) => calls.data.set(key, value)),
      delete: held((key) => calls.data.delete(key)),
    },
  };
}
