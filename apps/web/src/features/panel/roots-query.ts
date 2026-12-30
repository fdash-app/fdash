import type { CoreClient } from "@fdash-app/web-core";
import { callValue } from "../core-call.ts";

export const rootsQueryKey = ["roots"] as const;

/** The roots of the core, with how it writes its paths. */
export function rootsQuery(client: CoreClient) {
  return {
    queryKey: rootsQueryKey,
    // A panel that is drawn anew, as when a viewer opens on a phone, does not ask again.
    staleTime: 60_000,
    queryFn: async () => callValue(client.listRoots()),
  };
}
