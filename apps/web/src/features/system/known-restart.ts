import type { RestartStateDto } from "@fdash-app/contracts";
import { type KnownRestart, withRestart } from "@fdash-app/web-core";
import type { QueryClient } from "@tanstack/react-query";

/** TanStack Query key of what the page knows of a restart ({@link KnownRestart}); reloaded on `plugins.changed`. */
export const restartQueryKey = ["restart"] as const;

const knownRestart = (queryClient: QueryClient) => queryClient.getQueryData<KnownRestart>(restartQueryKey);

/** What the page knows with an answer of the core, which may be older than an event that came meanwhile. */
export async function askedRestart(
  queryClient: QueryClient,
  ask: () => Promise<RestartStateDto>,
): Promise<KnownRestart> {
  const answer = await ask();
  return withRestart(knownRestart(queryClient), answer);
}

/** Takes the state from an event, or from the answer to a request of the user. */
export function rememberRestart(queryClient: QueryClient, state: RestartStateDto): void {
  queryClient.setQueryData<KnownRestart>(restartQueryKey, (known) => withRestart(known, state));
  // A question on its way may be answered with an older state: ask again, as for the jobs.
  if (queryClient.isFetching({ queryKey: restartQueryKey }) > 0)
    void queryClient.invalidateQueries({ queryKey: restartQueryKey });
}
