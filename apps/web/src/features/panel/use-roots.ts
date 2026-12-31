/**
 * Where the roots enter the app: the core's storage and what the modules make of it (the user's names, hidden places,
 * added folders). Every view takes them from here; a choice of places asks web-core `offeredLocations`.
 */
import { type AppLocation, ENABLED_MODULES, type RootPresentation, rootsView } from "@fdash-app/web-core";
import { useQueries, useQuery } from "@tanstack/react-query";
import { useMemo } from "react";
import { useTranslation } from "react-i18next";
import { useCoreClient } from "../core-client-context.tsx";
import { userDocumentQuery } from "../user-data/user-data-sync.ts";
import { rootsQuery } from "./roots-query.ts";

const PRESENTATIONS: readonly RootPresentation[] = ENABLED_MODULES.rootPresentations;
const NO_LOCATIONS: readonly AppLocation[] = [];

export function useRoots() {
  const { t } = useTranslation();
  const client = useCoreClient();
  const roots = useQuery(rootsQuery(client));
  const records = useQueries({
    queries: PRESENTATIONS.map(({ data }) => userDocumentQuery(client, data)),
    combine: (results) => ({
      pending: results.some((result) => result.isPending),
      // What cannot be read changes nothing: every root is shown as the core names it.
      values: results.map((result, index) => result.data?.value ?? PRESENTATIONS[index]?.data.empty),
    }),
  });
  const homeName = t("panel.home");
  const view = useMemo(() => {
    // Not before the records are there: a hidden place must not show for a moment.
    if (records.pending || roots.data === undefined) return undefined;
    const { home } = roots.data;
    return PRESENTATIONS.reduce(
      (shown, { present }, index) => present(shown, records.values[index] as never),
      rootsView(roots.data.roots, home === undefined ? undefined : { path: home, name: homeName }),
    );
  }, [roots.data, records, homeName]);
  return {
    /** The roots of the storage, under the user's names. */
    data: view?.roots,
    /** What is offered to go to, the hidden ones marked. */
    locations: view?.locations ?? NO_LOCATIONS,
    error: roots.error,
    isError: roots.isError,
    isPending: roots.isPending || (records.pending && !roots.isError),
    isFetching: roots.isFetching,
  };
}
