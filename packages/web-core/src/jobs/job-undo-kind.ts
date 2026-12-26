import type { JobDto } from "@fdash-app/contracts";

/**
 * What a job that takes another one back is called (ADR-0055): its label is the one of the job it is about, so a word
 * says that it undoes it, or does it again when it took an undo back. `undefined`: an ordinary job. An undo whose job
 * is not in the list any more is an undo.
 */
export function jobUndoKind(job: JobDto, jobs: readonly JobDto[]): "undo" | "redo" | undefined {
  let kind: "undo" | "redo" | undefined;
  let current: JobDto | undefined = job;
  const seen = new Set<string>();
  while (current?.undoes !== undefined && !seen.has(current.id)) {
    seen.add(current.id);
    kind = kind === "undo" ? "redo" : "undo";
    const undoes: string = current.undoes;
    current = jobs.find((other) => other.id === undoes);
  }
  return kind;
}
