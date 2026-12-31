/**
 * Where the list of roots enters the app: the core's roots with what the modules make of them (the user's names,
 * hidden roots). Every view takes them from here; a choice of roots asks web-core `offeredRoots`.
 */
import type { AppRoot, RootPresentation } from "@fdash-app/web-core";
import { ENABLED_MODULES } from "@fdash-app/web-core";
import { useQueries, useQuery } from "@tanstack/react-query";
import { useMemo } from "react";
import { useCoreClient } from "../core-client-context.tsx";
import { userDocumentQuery } from "../user-data/user-data-sync.ts";
import { rootsQuery } from "./roots-query.ts";

const PRESENTATIONS: readonly RootPresentation[] = ENABLED_MODULES.rootPresentations;

export function useRoots() {
  const client = useCoreClient();
  const roots = useQuery({ ...rootsQuery(client), select: (answer) => answer.roots });
  const records = useQueries({
    queries: PRESENTATIONS.map(({ data }) => userDocumentQuery(client, data)),
    combine: (results) => ({
      pending: results.some((result) => result.isPending),
      // What cannot be read changes nothing: every root is shown as the core names it.
      values: results.map((result, index) => result.data?.value ?? PRESENTATIONS[index]?.data.empty),
    }),
  });
  const data = useMemo(
    (): readonly AppRoot[] | undefined =>
      // Not before the records are there: a hidden root must not show for a moment.
      records.pending
        ? undefined
        : roots.data &&
          PRESENTATIONS.reduce<readonly AppRoot[]>(
            (shown, { present }, index) => present(shown, records.values[index] as never),
            roots.data,
          ),
    [roots.data, records],
  );
  return {
    data,
    error: roots.error,
    isError: roots.isError,
    isPending: roots.isPending || (records.pending && !roots.isError),
    isFetching: roots.isFetching,
  };
}
