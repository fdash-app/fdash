interface Waiting<T> {
  readonly timeout?: number;
  readonly interval?: number;
  /** How far what is waited for has come. */
  readonly progress?: (answer: T) => string | undefined;
}

/**
 * Asks until the answer is accepted, and answers it. Unlike `expect.poll` it works in cases that run at the
 * same time, where Vitest does not know which one asks. It gives up after `timeout`, counted from when `progress` last
 * changed: what goes on is only slow. The limit of the case holds all the same, so one with much to do needs a longer one.
 */
export async function until<T>(
  ask: () => T | Promise<T>,
  accept: (answer: T) => boolean,
  { timeout = 20_000, interval = 50, progress = () => undefined }: Waiting<T> = {},
): Promise<T> {
  let end = Date.now() + timeout;
  let before: string | undefined;
  for (;;) {
    const answer = await ask();
    if (accept(answer)) return answer;
    const now = progress(answer);
    if (now !== before) end = Date.now() + timeout;
    before = now;
    if (Date.now() > end)
      throw new Error(`After ${timeout} ms the answer is still ${JSON.stringify(answer)?.slice(0, 2_000)}`);
    await new Promise((resolve) => setTimeout(resolve, interval));
  }
}
