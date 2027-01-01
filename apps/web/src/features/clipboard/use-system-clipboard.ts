import type { ClipboardFiles, ClipboardMode, SystemClipboardCalls } from "@fdash-app/web-core";
import { useQueryClient } from "@tanstack/react-query";
import { useMemo, useRef } from "react";
import { useCoreClient } from "../core-client-context.tsx";
import { submitPlanned } from "../files/file-actions.ts";
import { rememberJob, rememberStarted } from "../jobs/use-jobs.ts";
import type { ClipboardEvents } from "./clipboard-events.ts";

/**
 * The calls of the computer's clipboard (ADR-0063). A paste is an ordinary transfer job, planned and submitted
 * like a drop, which asks about existing names; a cut becomes a move and is used up only when the core took it.
 */
export function useSystemClipboard(
  files: ClipboardFiles | undefined,
  events: ClipboardEvents,
): SystemClipboardCalls | undefined {
  const client = useCoreClient();
  const queryClient = useQueryClient();
  const latest = useRef(events);
  latest.current = events;

  return useMemo(() => {
    if (files === undefined) return undefined;
    return {
      write: async (mode: ClipboardMode, sources) => {
        const written = await files.write(mode, sources);
        if (written.type === "problem") return latest.current.onUnavailable(written.reason);
        latest.current.onStored(mode, sources.length, written.onlyHere);
      },
      paste: async (targetDir) => {
        const read = await files.read();
        if (read.type === "problem") return latest.current.onUnavailable(read.reason);
        if (read.type === "nothing") return latest.current.onNothingToPaste(read.reason);
        if (read.type === "notItems") return latest.current.onNotItems(read);
        let accepted = false;
        try {
          const kind = read.mode === "cut" ? "move" : "copy";
          const plan = await client.transferPlan({
            // Pasted into the folder the items are in, a copy is made beside them; a move is refused.
            body: {
              kind,
              sources: read.sources,
              targetDir,
              conflictPolicy: "ask",
              copyIntoOwnFolder: "makeCopy",
            },
          });
          const job = await submitPlanned(client, plan);
          if (!job.ok) return latest.current.onFailed(job.error);
          accepted = true;
          rememberJob(queryClient, job.value);
          rememberStarted(queryClient, job.value, () => latest.current.onPasted(job.value.label));
        } finally {
          await files.pasted(read.token, accepted);
        }
      },
    };
  }, [client, queryClient, files]);
}
