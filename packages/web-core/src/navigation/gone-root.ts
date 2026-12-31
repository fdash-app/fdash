import type { RootDto, VfsPathDto } from "@fdash-app/contracts";

/**
 * Whether the location is in a root that the core does not have (any more): a disconnected folder, or one that left the
 * configuration. A drive or folder that is only not there stays listed. A mount is in the root of its archive.
 */
export function isRootGone(location: VfsPathDto, roots: readonly RootDto[]): boolean {
  if (location.mount !== undefined) return isRootGone(location.mount.source, roots);
  return !roots.some((root) => root.path.rootId === location.rootId);
}
