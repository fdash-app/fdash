/** Reads the answers of GitHub about artifacts and runs, and says whom to believe. */

/** This repository, as the variables of a job name it. */
export interface Repository {
  readonly name: string;
  readonly id: number;
}

/** The workflow whose runs build for others. */
const WORKFLOW = ".github/workflows/ci.yml";
/** Not `pull_request` in any form: its first commit can change the workflow to upload whatever it likes. */
const EVENTS: readonly unknown[] = ["push", "workflow_dispatch"];

export interface Artifact {
  readonly id: number;
  /** `sha256:<hex>` of the zip, empty when GitHub gives none. */
  readonly digest: string;
  readonly run: number;
}

type Fields = Readonly<Record<string, unknown>>;

function fields(value: unknown, what: string): Fields {
  if (typeof value !== "object" || value === null) throw new Error(`${what} is not an object`);
  return value as Fields;
}

/** The artifacts of the answer with exactly this name that are still there and belong to this repository. */
export function artifactsNamed(answer: unknown, name: string, repository: Repository): readonly Artifact[] {
  const { artifacts } = fields(answer, "The answer");
  if (!Array.isArray(artifacts)) throw new Error("The answer lists no artifacts");
  return artifacts.flatMap((entry: unknown) => {
    const artifact = fields(entry, "An artifact");
    const run = fields(artifact.workflow_run, "The run of an artifact");
    const ours = run.repository_id === repository.id && run.head_repository_id === repository.id;
    if (artifact.name !== name || artifact.expired !== false || !ours) return [];
    if (typeof artifact.id !== "number" || typeof run.id !== "number")
      throw new Error("An artifact has no id or run");
    const digest = typeof artifact.digest === "string" ? artifact.digest : "";
    return [{ id: artifact.id, digest, run: run.id }];
  });
}

/** Whether what a run uploaded may be taken: a push or manual run of our workflow on a branch of this repository. */
export function isTrustedRun(answer: unknown, repository: Repository): boolean {
  const run = fields(answer, "The run");
  const head = fields(run.head_repository, "The repository of the run");
  return EVENTS.includes(run.event) && head.full_name === repository.name && run.path === WORKFLOW;
}
