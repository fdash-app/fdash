import type { SystemActions, SystemItem } from "./system-actions.ts";

/**
 * Writes down what it is asked and does nothing: for the tests of the desktop app, so that none ever
 * starts a program. `append` adds one line to the record.
 */
export function recordingActions(append: (line: string) => Promise<void>): SystemActions {
  const record = async (how: "open" | "reveal", item: SystemItem) => {
    await append(`${JSON.stringify({ how, ...item })}\n`);
    return undefined;
  };
  return {
    open: (item) => record("open", item),
    reveal: (item) => record("reveal", item),
  };
}
