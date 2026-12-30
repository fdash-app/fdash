import { formatPathText, ROOTS_TEXT } from "@fdash-app/contracts";
import type {
  CallOptions,
  ClientResult,
  CoreClient,
  CoreClientError,
  TabLocation,
} from "@fdash-app/web-core";

/** What a typed path leads to: a location (a folder, or `null` for the roots overview), or `null` when it is not a folder. */
type TypedPath = { readonly location: TabLocation } | null;

/**
 * Resolves what was typed or pasted into a path field. The core reads the text (the web app has no parser of its own),
 * in the style its system writes paths; what it names then resolves as an address does.
 */
export async function resolveTypedPath(
  client: CoreClient,
  text: string,
  options: CallOptions = {},
): Promise<ClientResult<TypedPath>> {
  const read = await client.readTypedPath({ query: { text } }, options);
  if (!read.ok) return read;
  const { path } = read.value;
  if (path === undefined) return { ok: true, value: { location: null } };
  return resolveAddress(client, formatPathText(path), options);
}

/**
 * Resolves the path of a page address (the text form, `/media/Movies`; `/` is the roots overview)
 * to a location. The core parses the text and tells whether it is a folder. A path that does not
 * exist still leads to its location (owner decision 2026-12-21): the tab opens it and shows the
 * folder's usual "does not exist" error. A trailing `/` is forgiven (`/media/Movies/`); the old
 * `media:/Movies` form is not accepted (decisions log, 2026-12-20).
 */
export async function resolveAddress(
  client: CoreClient,
  text: string,
  options: CallOptions = {},
): Promise<ClientResult<TypedPath>> {
  let trimmed = text.trim();
  if (trimmed === ROOTS_TEXT) return { ok: true, value: { location: null } };
  // `…zip:/` is the root of a mount and keeps its slash.
  if (trimmed.endsWith("/") && !trimmed.endsWith(":/")) trimmed = trimmed.slice(0, -1);
  if (/^\/[^/]*$/.test(trimmed)) {
    const root = await client.getRoot({ query: { path: trimmed } }, options);
    if (!root.ok) return missing(client, trimmed, root, options);
    return { ok: true, value: { location: root.value.path } };
  }
  const stat = await client.stat({ query: { path: trimmed } }, options);
  if (!stat.ok) return missing(client, trimmed, stat, options);
  const { kind, symlink, path } = stat.value;
  const isFolder = kind === "directory" || symlink?.targetKind === "directory";
  return { ok: true, value: isFolder ? { location: path } : null };
}

/** A path the core did not find is still opened; any other failure is reported as it is. */
async function missing(
  client: CoreClient,
  text: string,
  failure: { readonly ok: false; readonly error: CoreClientError },
  options: CallOptions,
): Promise<ClientResult<TypedPath>> {
  if (failure.error.kind !== "api" || failure.error.code !== "NOT_FOUND") return failure;
  const parsed = await client.parsePath({ query: { path: text } }, options);
  return parsed.ok ? { ok: true, value: { location: parsed.value.path } } : parsed;
}
