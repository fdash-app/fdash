import type { JobAnswerDto, JobDto, PluginSettingsResponseDto, RootDto } from "@fdash-app/contracts";
import {
  applyJobEvent,
  type CallOptions,
  type CoreClient,
  type CoreClientError,
  type CoreSignal,
  changedRoots,
  isFinished,
  type JobActionKind,
  sortJobs,
} from "@fdash-app/web-core";
import { type QueryClient, useQuery, useQueryClient } from "@tanstack/react-query";
import { useCallback, useEffect, useState } from "react";
import { callValue } from "../core-call.ts";
import { useCoreClient } from "../core-client-context.tsx";
import { listingsQueryKey } from "../panel/listing-queries.ts";
import { rootsQueryKey } from "../panel/roots-query.ts";
import { pluginsQueryKey } from "../plugins/plugin-keys.ts";
import { allPluginSettingsKey, pluginSettingsKey } from "../plugins/plugin-settings-query.ts";
import { type StoredSettings, settingsQueryKey } from "../settings/use-settings.ts";
import { rememberRestart, restartQueryKey } from "../system/known-restart.ts";
import { userDataQueryKey } from "../user-data/user-data-sync.ts";

export const jobsQueryKey = ["jobs"] as const;

/** The user's jobs, newest and active first; kept current by {@link useCoreEvents}. */
export function useJobs(): {
  readonly jobs: readonly JobDto[];
  readonly loaded: boolean;
  /** When the list last came or changed. */
  readonly updatedAt: number;
  readonly error: Error | null;
} {
  const client = useCoreClient();
  const query = useQuery({
    queryKey: jobsQueryKey,
    queryFn: async () => (await callValue(client.listJobs())).jobs as readonly JobDto[],
    select: sortJobs,
  });
  return {
    jobs: query.data ?? [],
    loaded: query.isSuccess,
    updatedAt: query.dataUpdatedAt,
    error: query.error,
  };
}

/**
 * Applies a live signal to the query cache: job events patch the job list, a finished job and a
 * resync refresh listings, `settings.changed`, `plugin.settings.changed` and `userData.changed` reload newer data. The core
 * reports no changes other programs make to files: coming back to the window reloads the listings
 * (`useReloadOnReturn`). Exported for tests.
 */
export function applySignal(queryClient: QueryClient, signal: CoreSignal): void {
  if (signal.type === "resync") {
    const keys = [jobsQueryKey, settingsQueryKey, listingsQueryKey, rootsQueryKey, ["userData"]];
    for (const key of [...keys, pluginsQueryKey, restartQueryKey]) {
      void queryClient.invalidateQueries({ queryKey: key });
    }
    return;
  }
  if (signal.type !== "event") return;
  const { message } = signal;
  if (message.type === "settings.changed") {
    const known = queryClient.getQueryData<StoredSettings>(settingsQueryKey);
    if (known === undefined || known.revision < message.payload.revision) {
      void queryClient.invalidateQueries({ queryKey: settingsQueryKey });
    }
    return;
  }
  if (message.type === "plugin.settings.changed") {
    void queryClient.invalidateQueries({ queryKey: allPluginSettingsKey });
    const key = pluginSettingsKey(message.payload.pluginId);
    const known = queryClient.getQueryData<PluginSettingsResponseDto>(key);
    if (known === undefined || known.revision < message.payload.revision) {
      void queryClient.invalidateQueries({ queryKey: key });
    }
    return;
  }
  if (message.type === "userData.changed") {
    // A document's revision tells whether it is newer than the one known; items always reload.
    const key = userDataQueryKey(message.payload.key);
    const known = queryClient.getQueryData<{ readonly revision?: number }>(key);
    const { revision, id } = message.payload;
    if (
      id !== undefined ||
      known?.revision === undefined ||
      revision === undefined ||
      known.revision < revision
    ) {
      void queryClient.invalidateQueries({ queryKey: key });
    }
    return;
  }
  if (message.type === "roots.changed") {
    void reloadRoots(queryClient);
    return;
  }
  if (message.type === "plugins.changed") {
    // A staged or applied change also changes whether a restart is needed.
    void queryClient.invalidateQueries({ queryKey: pluginsQueryKey });
    void queryClient.invalidateQueries({ queryKey: restartQueryKey });
    return;
  }
  if (message.type === "system.restart") {
    rememberRestart(queryClient, message.payload.state);
    return;
  }
  const jobs = queryClient.getQueryData<readonly JobDto[]>(jobsQueryKey);
  if (jobs !== undefined) queryClient.setQueryData(jobsQueryKey, applyJobEvent(jobs, message));
  // A list request on its way may answer with a state older than this event: ask again (the core
  // saves a job before announcing it, so the new answer includes the event).
  if (message.type.startsWith("job.") && queryClient.isFetching({ queryKey: jobsQueryKey }) > 0) {
    void queryClient.invalidateQueries({ queryKey: jobsQueryKey });
  }
  if (message.type === "job.updated" && isFinished(message.payload.job) && !message.payload.job.task?.quiet) {
    void queryClient.invalidateQueries({ queryKey: listingsQueryKey });
  }
}

/**
 * Keeps the roots current in a window that applies no other events: one with a detached tab, whose lists of roots
 * (the folder picker) and shown folder follow the disks as those of the app do.
 */
export function useRootsEvents(): void {
  const client = useCoreClient();
  const queryClient = useQueryClient();
  useEffect(
    () =>
      client.subscribe((signal) => {
        const isOfRoots = signal.type === "event" && signal.message.type === "roots.changed";
        // After a gap in the events a change of the disks may be among what was missed.
        if (signal.type === "resync") void queryClient.invalidateQueries({ queryKey: rootsQueryKey });
        else if (isOfRoots) applySignal(queryClient, signal);
      }),
    [client, queryClient],
  );
}

/**
 * A disk came or went: the roots are read again, and then what is shown of the ones that did, which says so when its
 * disk is gone and lists when it is back. Other folders are left alone, as reading one may wake its disk.
 */
async function reloadRoots(queryClient: QueryClient): Promise<void> {
  const roots = () =>
    queryClient.getQueryData<{ readonly roots: readonly RootDto[] }>(rootsQueryKey)?.roots ?? [];
  const before = roots();
  await queryClient.invalidateQueries({ queryKey: rootsQueryKey });
  const changed = changedRoots(before, roots());
  await queryClient.invalidateQueries({
    queryKey: listingsQueryKey,
    // The key is the folder in the text form, which begins with its root.
    predicate: ({ queryKey }) => changed.has(String(queryKey[1]).split("/")[1] ?? ""),
  });
}

/** Listens to the core's live events while the app runs; returns whether the connection is up. */
export function useCoreEvents(): boolean {
  const client = useCoreClient();
  const queryClient = useQueryClient();
  const [connected, setConnected] = useState(true);
  useEffect(
    () =>
      client.subscribe((signal) => {
        if (signal.type === "connection") setConnected(signal.connected);
        else applySignal(queryClient, signal);
      }),
    [client, queryClient],
  );
  return connected;
}

/**
 * Adds a job the core returned to the list when its event has not arrived yet. A job already listed
 * stays as its events left it: a reply can arrive after a newer event (the job finished between
 * the core's reply and its arrival), and events are ordered while replies are not. One exception:
 * a listed job still waiting for Start that the reply shows started (a paste or Start turns the
 * waiting job itself into the job, with its id) takes the reply, so its chip changes in place at
 * once and a second Ctrl+V does not find it. Answers the job as it is known now.
 */
export function rememberJob(queryClient: QueryClient, job: JobDto): JobDto {
  const jobs = queryClient.getQueryData<readonly JobDto[]>(jobsQueryKey);
  if (jobs === undefined) return job;
  const known = jobs.find((listed) => listed.id === job.id);
  if (known === undefined) {
    queryClient.setQueryData(jobsQueryKey, [...jobs, job]);
    return job;
  }
  if (known.status !== "draft" || job.status === "draft") return known;
  queryClient.setQueryData(
    jobsQueryKey,
    jobs.map((listed) => (listed.id === job.id ? job : listed)),
  );
  return job;
}

const startedListeners = new WeakMap<QueryClient, Set<(job: JobDto) => void>>();

/** Tells `listener` of every job that {@link rememberStarted} gets; returns how to stop. */
export function onStartedHere(queryClient: QueryClient, listener: (job: JobDto) => void): () => void {
  const listeners = startedListeners.get(queryClient) ?? new Set();
  startedListeners.set(queryClient, listeners.add(listener));
  return () => void listeners.delete(listener);
}

/**
 * {@link rememberJob} for a job a reply says was started: `announce` says so, unless the job is known
 * to have ended already. A short job may end before its reply is read; its end is announced then,
 * and "Started" must not replace that.
 */
export function rememberStarted(queryClient: QueryClient, job: JobDto, announce: () => void): void {
  for (const listener of startedListeners.get(queryClient) ?? []) listener(job);
  if (!isFinished(rememberJob(queryClient, job))) announce();
}

export type JobAction = JobActionKind;

/** Runs a job action and the answer to a question; resolves to the error or `null`. */
export function useJobActions() {
  const client = useCoreClient();
  const queryClient = useQueryClient();
  const run = useCallback(
    (jobId: string, action: JobAction) => runJobAction(client, queryClient, jobId, action),
    [client, queryClient],
  );
  const answer = useCallback(
    async (
      jobId: string,
      reply: JobAnswerDto,
      options: CallOptions = {},
    ): Promise<CoreClientError | null> => {
      const result = await client.answerJob({ params: { id: jobId }, body: reply }, options);
      if (!result.ok) return result.error;
      rememberJob(queryClient, result.value);
      return null;
    },
    [client, queryClient],
  );
  return { run, answer };
}

async function runJobAction(
  client: CoreClient,
  queryClient: QueryClient,
  jobId: string,
  action: JobAction,
): Promise<CoreClientError | null> {
  if (action === "discard") {
    const result = await client.discardJob({ params: { id: jobId } });
    if (!result.ok) return result.error;
    const jobs = queryClient.getQueryData<readonly JobDto[]>(jobsQueryKey);
    if (jobs !== undefined)
      queryClient.setQueryData(
        jobsQueryKey,
        jobs.filter((job) => job.id !== jobId),
      );
    return null;
  }
  const result =
    action === "cancel"
      ? await client.cancelJob({ params: { id: jobId } })
      : await client.resumeJob({ params: { id: jobId } });
  if (!result.ok) return result.error;
  rememberJob(queryClient, result.value);
  return null;
}
