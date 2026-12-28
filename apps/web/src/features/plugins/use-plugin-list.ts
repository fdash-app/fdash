import { useQuery } from "@tanstack/react-query";
import { callValue } from "../core-call.ts";
import { useCoreClient } from "../core-client-context.tsx";
import { pluginsQueryKey } from "./plugin-keys.ts";

/** The installed plugins (`GET /plugins`), one query shared by every part that needs them. */
export function usePluginList() {
  const client = useCoreClient();
  return useQuery({
    queryKey: pluginsQueryKey,
    // Live events keep it current: a part that is drawn anew does not ask again.
    staleTime: 60_000,
    queryFn: async () => (await callValue(client.listPlugins())).plugins,
  });
}
