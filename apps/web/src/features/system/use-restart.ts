import type { RestartMode } from "@fdash-app/contracts";
import { type CoreClientError, type KnownRestart, restartPhase } from "@fdash-app/web-core";
import { useQuery, useQueryClient } from "@tanstack/react-query";
import { useCallback, useEffect } from "react";
import { callValue } from "../core-call.ts";
import { useCoreClient } from "../core-client-context.tsx";
import { askedRestart, rememberRestart, restartQueryKey } from "./known-restart.ts";

/** How often the restart overlay asks whether the core is back. */
const RESTART_POLL_MS = 1000;

/** What the page knows of a restart. `polls`: asks again and again while one runs. */
const useKnownRestart = <Data>(select: (known: KnownRestart) => Data, polls = false) => {
  const client = useCoreClient();
  const queryClient = useQueryClient();
  return useQuery({
    queryKey: restartQueryKey,
    queryFn: () => askedRestart(queryClient, () => callValue(client.getRestartState())),
    refetchInterval: ({ state }) =>
      polls && restartPhase(state.data) === "restarting" ? RESTART_POLL_MS : false,
    retry: false,
    select,
  });
};

const stateOf = ({ state }: KnownRestart) => state;

/**
 * The core's restart state (brief 8.4, 11.11), kept current by `system.restart` events and
 * reloaded with the plugins (`plugins.changed`) and after a reconnect.
 */
export const useRestartState = () => useKnownRestart(stateOf);

/** Requests and cancels a restart; the answer is the new state at once (the event follows). */
export function useRestartActions(onError: (error: CoreClientError) => void) {
  const client = useCoreClient();
  const queryClient = useQueryClient();
  const settle = useCallback(
    (result: Awaited<ReturnType<typeof client.getRestartState>>) => {
      if (result.ok) rememberRestart(queryClient, result.value);
      else onError(result.error);
    },
    [queryClient, onError],
  );
  return {
    request: (mode: RestartMode) => void client.requestRestart({ body: { mode } }).then(settle),
    cancel: () => void client.cancelRestart().then(settle),
  };
}

/**
 * The restart overlay's phase (brief 11.11): shown from the moment a restart begins; while it
 * shows, the state is asked for every second, and once the core answers with another start id the page reloads by itself (`reload`), so new plugin pages and
 * settings come with it.
 */
export function useRestartOverlay(reload: () => void): boolean {
  const phase = useKnownRestart(restartPhase, true).data ?? "none";
  useEffect(() => {
    if (phase === "restarted") reload();
  }, [phase, reload]);
  return phase !== "none";
}
