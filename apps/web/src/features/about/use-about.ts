import { API_VERSION } from "@fdash-app/contracts";
import { useQuery } from "@tanstack/react-query";
import { CLIENT_BUILD, CLIENT_COMMIT } from "../../infrastructure/version-watcher.ts";
import { callValue } from "../core-call.ts";
import { useCoreClient } from "../core-client-context.tsx";

/** fdash's source code, also the AGPL source offer (ADR-0030). */
export const SOURCE_URL = "https://github.com/fdash-app/fdash";

/** The author named in About (owner decision 2026-12-21). */
export const AUTHOR = "Ondřej Slíva";

export interface AboutVersions {
  /** The core's version (the server and its image), once it answered. */
  readonly core: string | undefined;
  /** This web app's build, when it is another one than the core's. */
  readonly web: string | undefined;
  /** The HTTP API version this web app speaks (ADR-0015), the compatibility contract. */
  readonly api: string;
}

/** The core's version with the commit it was made from, which this web app knows when both are of the same build. */
export const versionWithCommit = (core: string, build: string, commit: string): string =>
  core === build && commit !== "" ? `${core} (${commit})` : core;

/** The versions About shows: the core asks the server's health check, the rest is built in. */
export function useAboutVersions(): AboutVersions {
  const client = useCoreClient();
  const health = useQuery({
    queryKey: ["health"],
    queryFn: () => callValue(client.health()),
    staleTime: 60_000,
  });
  const core = health.data?.version;
  return {
    core: core === undefined ? undefined : versionWithCommit(core, CLIENT_BUILD, CLIENT_COMMIT),
    web: core === CLIENT_BUILD ? undefined : CLIENT_BUILD,
    api: API_VERSION,
  };
}
