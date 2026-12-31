/**
 * The rules of what the user says about places: how the records make the shown roots and locations, and how a change
 * writes them. A record about a root that says nothing any more is removed; an added folder stays until it is removed.
 */
import {
  formatSegmentDisplay,
  type LocationRecordDto,
  MAX_LOCATION_NAME_LENGTH,
  type VfsPathDto,
} from "@fdash-app/contracts";
import { type AppLocation, isRootPath, type RootsView } from "../../roots/app-root.ts";
import { sameLocation } from "../../workspace/tab-location.ts";

/** The view with the user's names, the marks of the hidden ones and, after the storage, the added folders. */
export function presentLocations(view: RootsView, records: readonly LocationRecordDto[]): RootsView {
  const about = (path: VfsPathDto) => records.find((record) => sameLocation(record.path, path));
  const roots = view.roots.map((root) => {
    const name = about(root.path)?.name;
    return name === undefined ? root : { ...root, label: name, configuredLabel: root.label };
  });
  const known = view.locations.map((location) => said(location, about(location.path)));
  const added = records
    .filter((record) => !isRootPath(record.path))
    .filter((record) => !view.locations.some((location) => sameLocation(location.path, record.path)))
    .map((record) => said(addedFolder(view, record.path), record));
  return { roots, locations: [...known, ...added] };
}

function addedFolder(view: RootsView, path: VfsPathDto): AppLocation {
  const under = view.roots.find((root) => root.path.rootId === path.rootId);
  return {
    path,
    label: formatSegmentDisplay(path.segments.at(-1) ?? path.rootId),
    readOnly: under?.capabilities.writable === false,
    added: true,
  };
}

function said(location: AppLocation, record: LocationRecordDto | undefined): AppLocation {
  if (record === undefined) return location;
  const { hidden, name } = record;
  return {
    ...location,
    ...(hidden === true ? { hidden } : {}),
    ...(name === undefined ? {} : { label: name, originalName: location.label }),
  };
}

/** The records with the folder added; one that is there already stays as it is. */
export function withLocationAdded(
  records: readonly LocationRecordDto[],
  path: VfsPathDto,
): LocationRecordDto[] {
  const there = records.some((record) => sameLocation(record.path, path));
  return there || isRootPath(path) ? [...records] : [...records, { path }];
}

/** The records without the one of `path`. No file is touched. */
export function withLocationRemoved(
  records: readonly LocationRecordDto[],
  path: VfsPathDto,
): LocationRecordDto[] {
  return records.filter((record) => !sameLocation(record.path, path));
}

/** The records with the place hidden or shown. */
export function withLocationHidden(
  records: readonly LocationRecordDto[],
  path: VfsPathDto,
  hidden: boolean,
): LocationRecordDto[] {
  return changed(records, path, ({ name }) => ({ name, hidden: hidden ? true : undefined }));
}

/**
 * The records with the place named `name` (trimmed, at most the longest name); `null`, an empty name and its own one
 * (`original`) take the user's name away.
 */
export function withLocationName(
  records: readonly LocationRecordDto[],
  path: VfsPathDto,
  name: string | null,
  original: string,
): LocationRecordDto[] {
  const trimmed = (name?.trim() ?? "").slice(0, MAX_LOCATION_NAME_LENGTH).trim();
  const own = trimmed === "" || trimmed === original ? undefined : trimmed;
  return changed(records, path, ({ hidden }) => ({ name: own, hidden }));
}

function changed(
  records: readonly LocationRecordDto[],
  path: VfsPathDto,
  change: (record: LocationRecordDto) => {
    readonly name?: string | undefined;
    readonly hidden?: boolean | undefined;
  },
): LocationRecordDto[] {
  const at = records.findIndex((record) => sameLocation(record.path, path));
  const { name, hidden } = change(records[at] ?? { path });
  if (name === undefined && hidden === undefined && isRootPath(path)) {
    return withLocationRemoved(records, path);
  }
  const next = {
    path,
    ...(name === undefined ? {} : { name }),
    ...(hidden === undefined ? {} : { hidden }),
  };
  return at === -1 ? [...records, next] : records.toSpliced(at, 1, next);
}
