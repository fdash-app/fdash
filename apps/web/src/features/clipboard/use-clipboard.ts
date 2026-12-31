import type { JobDto, JobLabelDto } from "@fdash-app/contracts";
import {
  type ClipboardActions,
  type ClipboardMode,
  type CoreClientError,
  type DraftCalls,
  draftClipboard,
} from "@fdash-app/web-core";
import { useQueryClient } from "@tanstack/react-query";
import { useMemo, useRef } from "react";
import { useCoreClient } from "../core-client-context.tsx";
import { rememberJob, rememberStarted, useJobActions } from "../jobs/use-jobs.ts";

export interface ClipboardEvents {
  /** Items went to the clipboard: the selection did its job. */
  readonly onStored: (mode: ClipboardMode, count: number) => void;
  /** A paste started as a job (its label, which the app renders). */
  readonly onPasted: (label: JobLabelDto) => void;
  readonly onFailed: (error: CoreClientError) => void;
}

/**
 * The clipboard (brief 11.5) that `ClipboardActions` is: here alone one is chosen, the core's drafts.
 * A paste asks about existing names in the job (conflict policy `ask`); clearing discards the draft
 * job.
 */
export function useClipboard(events: ClipboardEvents, jobs: readonly JobDto[]): ClipboardActions {
  const client = useCoreClient();
  const queryClient = useQueryClient();
  const { run } = useJobActions();
  const latest = useRef(events);
  latest.current = events;

  const calls = useMemo(
    (): DraftCalls => ({
      create: async (mode, sources) => {
        const result = await client.createDraft({ body: { kind: mode, sources: [...sources] } });
        if (!result.ok) return latest.current.onFailed(result.error);
        rememberJob(queryClient, result.value);
        latest.current.onStored(mode, sources.length);
      },
      paste: async (jobId, targetDir) => {
        const result = await client.pasteDraft({
          params: { id: jobId },
          body: { targetDir, conflictPolicy: "ask" },
        });
        if (!result.ok) return latest.current.onFailed(result.error);
        rememberStarted(queryClient, result.value, () => latest.current.onPasted(result.value.label));
      },
      discard: async (jobId) => {
        const error = await run(jobId, "discard");
        if (error !== null) latest.current.onFailed(error);
      },
    }),
    [client, queryClient, run],
  );
  return useMemo(() => draftClipboard(jobs, calls), [jobs, calls]);
}
