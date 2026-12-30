import { ERROR_CODES, type ErrorCode } from "@fdash-app/contracts";
import type { CoreClientError } from "../ports/core-client.ts";

/**
 * What to tell the user about a failed core call, as a code the app translates (brief 11.10): the
 * error code, or for an invalid plan (`VALIDATION_ERROR` with `details.issues`) the code of its
 * first issue, which says why (for example `CYCLE`). `rootMissing`: the folder of a root is not there,
 * for example an unplugged drive; `otherDisk`: a job is for
 * the disk that was in the drive before; `networkPath`, `noDrive`: a typed Windows path
 * names another computer, or a drive the core does not have; `startedOtherwise`: a plan runs already, with other choices; `restartFirst`: the last change of a plugin is finished only at the next start. `network` and `protocol` stand for failures without an answer of the
 * core. `pluginNotRunning`: the plugin that is needed was switched off or removed; `pluginRefused`: fdash does not run its version; `errorValues` says which and why.
 */
export type ErrorReason =
  | ErrorCode
  | "rootMissing"
  | "otherDisk"
  | "startedOtherwise"
  | "restartFirst"
  | "pluginNotRunning"
  | "pluginRefused"
  | "networkPath"
  | "noDrive"
  | "network"
  | "protocol";

const CODES: ReadonlySet<string> = new Set(ERROR_CODES);

export function errorReason(error: CoreClientError): ErrorReason {
  if (error.kind !== "api") return error.kind;
  if (error.code === "IO_ERROR" && error.details?.reason === "rootMissing") return "rootMissing";
  if (error.code === "IO_ERROR" && error.details?.reason === "otherDisk") return "otherDisk";
  if (error.code === "UNSUPPORTED" && error.details?.reason === "networkPath") return "networkPath";
  if (error.code === "NOT_FOUND" && error.details?.reason === "noDrive") return "noDrive";
  if (error.code === "PLUGIN_ERROR" && error.details?.reason === "notRunning") {
    return error.details.status === "failed" ? "pluginRefused" : "pluginNotRunning";
  }
  if (error.code === "CONFLICT") {
    const reason = error.details?.reason;
    return reason === "restartFirst" || reason === "startedOtherwise" ? reason : error.code;
  }
  if (error.code !== "VALIDATION_ERROR") return error.code;
  const issues = error.details?.issues;
  if (!Array.isArray(issues)) return error.code;
  for (const issue of issues as readonly unknown[]) {
    const code = typeof issue === "object" && issue !== null ? (issue as { code?: unknown }).code : undefined;
    if (typeof code === "string" && CODES.has(code) && code !== "VALIDATION_ERROR") return code as ErrorCode;
  }
  return error.code;
}

/** What the text of an error names: for a plugin that does not run its id and why, as the list of plugins says it. */
export function errorValues(error: CoreClientError): Readonly<Record<string, string>> {
  if (error.kind !== "api" || error.details?.reason !== "notRunning") return {};
  const text = (name: string) => {
    const value = error.details?.[name];
    return typeof value === "string" ? value : "";
  };
  return { plugin: text("pluginId"), why: text("why") };
}
