import { afterEach, vi } from "vitest";
import { leaveActScopes } from "./act-scope.ts";

/** Longer than `waitFor` and `findBy` go on asking, which is the longest an abandoned test waits for something. */
const LAST_WAIT_MS = 1_100;

/**
 * Setup file of the suite `web`, whose files share a worker. Vitest gives up on a test that takes too long but cannot stop it: it
 * goes on beside the next ones. So the next test waits until that one has found its elements gone and ended, and starts
 * with React as it was. Without this one such test failed all later files of its worker.
 */
afterEach(async ({ task }) => {
  const errors = task.result?.errors ?? [];
  if (!errors.some(({ message }) => message.startsWith("Test timed out"))) return;
  vi.useRealTimers();
  await new Promise((resolve) => setTimeout(resolve, LAST_WAIT_MS));
  await leaveActScopes();
});
