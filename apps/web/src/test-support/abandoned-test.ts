import { afterAll, beforeEach, type TestContext, vi } from "vitest";
import { leaveActScopes } from "./act-scope.ts";

/** What a test of this suite may take, so nothing an abandoned one still waits for can be waited for longer. */
const LAST_WAIT_MS = 5_000;
const OUT_OF_TIME = /^(Test|Hook) timed out/;

let before: TestContext["task"] | undefined;

/**
 * Setup file of the suite `web`, whose files share a worker. Vitest gives up on a test or a hook that takes too long but cannot
 * stop it: it goes on beside the next ones. So the next test waits until that one has found its elements gone and ended, and starts
 * with React as it was. Without this one such test failed all later files of its worker. Not in `afterEach`: Vitest leaves out
 * the others when one of them runs out of time.
 */
async function letItEnd() {
  const errors = before?.result?.errors ?? [];
  before = undefined;
  if (!errors.some(({ message }) => OUT_OF_TIME.test(message))) return;
  vi.useRealTimers();
  await new Promise((resolve) => setTimeout(resolve, LAST_WAIT_MS));
  await leaveActScopes();
}

beforeEach(async ({ task }) => {
  await letItEnd();
  before = task;
});
afterAll(letItEnd);
