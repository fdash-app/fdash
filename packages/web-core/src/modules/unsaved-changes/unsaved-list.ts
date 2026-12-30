/** The files with unsaved changes as the module knows them: read once, then kept up to date by the core's events. */
import type { ChangedFileDto, ChangedFileEventDto } from "@fdash-app/contracts";

/** The list after an event: a file whose changes ended leaves it, any other one is added or replaced. */
export function withChangedFile(
  list: readonly ChangedFileDto[],
  { file, ended }: ChangedFileEventDto,
): readonly ChangedFileDto[] {
  const others = list.filter((each) => each.id !== file.id);
  return ended === undefined ? [...others, file] : others;
}

/** Newest change first. */
export function listedChanges(list: readonly ChangedFileDto[]): readonly ChangedFileDto[] {
  return list.toSorted((a, b) => b.changedAt - a.changedAt);
}
