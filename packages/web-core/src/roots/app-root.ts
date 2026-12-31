/**
 * Storage and Locations as the app shows them (ADR-0064): the core's roots with the user's names, and the list of
 * places offered to go to. Both are made once, where the roots enter the app (`useRoots`, from the modules'
 * `rootPresentations`). Names of roots are looked up in the roots; only a choice of places asks the locations, with
 * {@link offeredLocations}.
 */
import type { RootDto, VfsPathDto } from "@fdash-app/contracts";
import { sameLocation } from "../workspace/tab-location.ts";

export interface AppRoot extends RootDto {
  /** The root's own name, only where `label` is another one that the user gave. */
  readonly configuredLabel?: string;
}

/** A place offered to go to: a root of the storage, or a link to a folder in it. */
export interface AppLocation {
  readonly path: VfsPathDto;
  readonly label: string;
  /** Its own name, only where `label` is another one that the user gave. */
  readonly originalName?: string;
  readonly volumeName?: string;
  readonly readOnly: boolean;
  /** Left out of every choice of a place. Paths on it work as before. */
  readonly hidden?: boolean;
  /** A folder that the user added, so it can be removed. */
  readonly added?: boolean;
}

export interface RootsView {
  readonly roots: readonly AppRoot[];
  readonly locations: readonly AppLocation[];
}

/** Whether nothing of the storage stands above `path`. */
export function isRootPath(path: VfsPathDto): boolean {
  return path.segments.length === 0 && path.mount === undefined;
}

/**
 * The view before the user said anything: every root is a location, and before them the user's home folder where the
 * core tells one and it is no root itself.
 */
export function rootsView(
  roots: readonly RootDto[],
  home?: { readonly path: VfsPathDto; readonly name: string },
): RootsView {
  const storage = roots.map(
    (root): AppLocation => ({
      path: root.path,
      label: root.label,
      ...(root.volumeName === undefined ? {} : { volumeName: root.volumeName }),
      readOnly: !root.capabilities.writable,
    }),
  );
  if (home === undefined || storage.some((one) => sameLocation(one.path, home.path))) {
    return { roots, locations: storage };
  }
  const under = roots.find((root) => root.path.rootId === home.path.rootId);
  const first = { path: home.path, label: home.name, readOnly: under?.capabilities.writable === false };
  return { roots, locations: [first, ...storage] };
}

/** The locations a choice offers, in their order. */
export function offeredLocations(locations: readonly AppLocation[]): readonly AppLocation[] {
  return locations.filter((location) => location.hidden !== true);
}
