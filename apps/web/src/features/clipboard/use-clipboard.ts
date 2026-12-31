import type { JobDto, JobLabelDto } from "@fdash-app/contracts";
import type { ClipboardActions, CoreClientError, DraftMode } from "@fdash-app/web-core";
import { useQueryClient } from "@tanstack/react-query";
import { useMemo, useRef } from "react";
import { useCoreClient } from "../core-client-context.tsx";
import { jobsQueryKey, rememberJob, rememberStarted } from "../jobs/use-jobs.ts";

export interface ClipboardEvents {
  /** Items went to the clipboard (a new draft): the selection did its job. */
  readonly onStored: (mode: DraftMode, count: number) => void;
  /** A paste started as a job (its label, which the app renders). */
  readonly onPasted: (label: JobLabelDto) => void;
  readonly onFailed: (error: CoreClientError) => void;
}

/**
 * The clipboard (brief 11.5) on the core's drafts API: `ClipboardActions` for the clipboard
 * commands. A paste asks about existing names in the job (conflict policy `ask`); clearing discards
 * the draft job.
 */
export function useClipboard(events: ClipboardEvents): ClipboardActions {
  const client = useCoreClient();
  const queryClient = useQueryClient();
  const latest = useRef(events);
  latest.current = events;

  return useMemo((): ClipboardActions => {
    const stored = (job: JobDto, mode: DraftMode, count: number) => {
      rememberJob(queryClient, job);
      latest.current.onStored(mode, count);
    };
    return {
      createDraft: async (mode, sources) => {
        const result = await client.createDraft({ body: { kind: mode, sources: [...sources] } });
        if (result.ok) stored(result.value, mode, sources.length);
        else latest.current.onFailed(result.error);
      },
      pasteDraft: async (draftId, targetDir) => {
        const result = await client.pasteDraft({
          params: { id: draftId },
          body: { targetDir, conflictPolicy: "ask" },
        });
        if (!result.ok) return latest.current.onFailed(result.error);
        rememberStarted(queryClient, result.value, () => latest.current.onPasted(result.value.label));
      },
      startDraft: async (draftId, targetDir) => {
        const result = await client.startDraft({ params: { id: draftId }, body: { targetDir } });
        if (!result.ok) return latest.current.onFailed(result.error);
        rememberStarted(queryClient, result.value, () => latest.current.onPasted(result.value.label));
      },
      clearDraft: async (draftId) => {
        const result = await client.discardJob({ params: { id: draftId } });
        if (!result.ok) return latest.current.onFailed(result.error);
        const jobs = queryClient.getQueryData<readonly JobDto[]>(jobsQueryKey);
        if (jobs !== undefined)
          queryClient.setQueryData(
            jobsQueryKey,
            jobs.filter((job) => job.id !== draftId),
          );
      },
    };
  }, [client, queryClient]);
}
