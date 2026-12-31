import type { JobLabelDto, VfsPathDto } from "@fdash-app/contracts";
import type { CoreClientError } from "@fdash-app/web-core";
import { useQueryClient } from "@tanstack/react-query";
import { useCallback, useRef } from "react";
import { useCoreClient } from "../core-client-context.tsx";
import { rememberStarted } from "./use-jobs.ts";

export interface StartEvents {
  /** The job started (its label, which the app renders). */
  readonly onPasted: (label: JobLabelDto) => void;
  readonly onFailed: (error: CoreClientError) => void;
}

/** Start on a job waiting for it (`job.start`, ADR-0027), of any kind. */
export function useStartWaitingJob(events: StartEvents) {
  const client = useCoreClient();
  const queryClient = useQueryClient();
  const latest = useRef(events);
  latest.current = events;
  return useCallback(
    async (jobId: string, targetDir: VfsPathDto) => {
      const result = await client.startDraft({ params: { id: jobId }, body: { targetDir } });
      if (!result.ok) return latest.current.onFailed(result.error);
      rememberStarted(queryClient, result.value, () => latest.current.onPasted(result.value.label));
    },
    [client, queryClient],
  );
}
