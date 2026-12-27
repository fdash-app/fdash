import type { RestartMode } from "@fdash-app/contracts";
import { type CoreClientError, type KnownRestart, restartPhase } from "@fdash-app/web-core";
import { useQuery, useQueryClient } from "@tanstack/react-query";
import { useCallback, useEffect, useState } from "react";
import { callValue } from "../core-call.ts";
import { useCoreClient } from "../core-client-context.tsx";
import { schedule } from "../schedule.ts";
import { askedRestart, rememberRestart, restartQueryKey } from "./known-restart.ts";

/** How often the restart overlay asks whether the core is back. */
const RESTART_POLL_MS = 1000;
/** A page that is to be loaded again is gone by then. The time stands still while the browser asks the user. */
const STAYED_AFTER_MS = 2000;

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

/** `covered`: nothing can be done in the page now. `stayed`: fdash has restarted, and the page is still the one from before. */
export type RestartedPage = "none" | "covered" | "stayed";

/**
 * What a restart does to the page (brief 11.11): it is covered from the moment the restart begins; the
 * state is asked for every second, and once the core answers with another start id the page reloads by
 * itself (`reload`), so new plugin pages and settings come with it. A page that is still there after
 * that stayed, as the user chose when the browser asked about an unsent text: it is uncovered, so that
 * the text can be copied.
 */
export function useRestart(reload: () => void): RestartedPage {
  const phase = useKnownRestart(restartPhase, true).data ?? "none";
  const [hasStayed, setStayed] = useState(false);
  useEffect(() => {
    if (phase !== "restarted") return;
    reload();
    return schedule(STAYED_AFTER_MS, () => setStayed(true));
  }, [phase, reload]);
  if (phase === "none") return "none";
  return hasStayed ? "stayed" : "covered";
}
