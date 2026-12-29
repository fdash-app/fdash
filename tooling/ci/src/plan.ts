import { contentHash, type TreeFile } from "./content-hash.ts";
import { type BuildJob, buildsFor, CORE_IGNORES, gatedJobs, RUNNERS } from "./gated-jobs.ts";
import { type Images, recordKey, recordName } from "./records.ts";

/** An entry of a job's matrix as the workflow reads it. */
interface MatrixEntry {
  readonly id: string;
  readonly name: string;
  readonly runner: string;
  /** What `.github/actions/record-pass` records after the steps. */
  readonly pass: string;
  readonly [setting: string]: string;
}

export interface Plan {
  /** Whether everything runs, built from nothing. */
  readonly full: boolean;
  /** The parts to run, for every gated job. */
  readonly jobs: Readonly<Record<string, readonly MatrixEntry[]>>;
  /** The jobs that build for others and have somebody to build for. */
  readonly builds: readonly BuildJob[];
  /** Names the debug build of this content; the jobs that build it add the image. */
  readonly coreContent: string;
  /** The records because of which other parts are left out, by the part. */
  readonly passed: Readonly<Record<string, string>>;
  /** The parts left out because this run packages the same for good, beside its verdict. */
  readonly leftToPackages: readonly string[];
}

export interface RunEvent {
  readonly name: string;
  readonly ref: string;
  /** Whether the commit has a version that is not released yet (`check` in tooling/release). */
  readonly hasPackages: boolean;
}

/** Nothing that ran earlier counts when somebody starts the workflow by hand. */
export const isFull = ({ name }: RunEvent): boolean => name === "workflow_dispatch";

/** Whether the run makes the packages of the commit to keep them, which the verdict does not wait for. */
const makesPackages = ({ name, ref, hasPackages }: RunEvent): boolean =>
  name === "push" && ref === "refs/heads/dev" && hasPackages;

/** Plans a run. `hasPassed` answers whether somebody trusted left the record; a full run never asks. */
export async function makePlan(
  tree: readonly TreeFile[],
  images: Images,
  event: RunEvent,
  hasPassed: (key: string) => Promise<boolean>,
): Promise<Plan> {
  const full = isFull(event);
  const passed: Record<string, string> = {};
  const builds = new Set<BuildJob>();
  const leftToPackages: string[] = [];
  const planned = gatedJobs.map(async ([id, job]) => {
    const entries = job.parts.map(async (part): Promise<readonly MatrixEntry[]> => {
      if (job.makesPackages === true && makesPackages(event)) {
        leftToPackages.push(part.id);
        for (const build of buildsFor(job, part)) builds.add(build);
        return [];
      }
      const pass = recordName(part.id, contentHash(tree, job.ignores, part.reads));
      const key = recordKey(pass, images[part.runner]);
      if (!full && (await hasPassed(key))) {
        passed[part.id] = key;
        return [];
      }
      for (const build of buildsFor(job, part)) builds.add(build);
      return [{ ...part.settings, id: part.id, name: part.name, runner: RUNNERS[part.runner], pass }];
    });
    return [id, (await Promise.all(entries)).flat()] as const;
  });
  const jobs = Object.fromEntries(await Promise.all(planned));
  const coreContent = contentHash(tree, CORE_IGNORES);
  return { full, jobs, builds: [...builds].sort(), coreContent, passed, leftToPackages };
}

/** The plan as the page of the run shows it. */
export function planSummary({ full, jobs, builds, passed, leftToPackages }: Plan): string {
  const leftOut = (part: string) =>
    leftToPackages.includes(part)
      ? "packaged beside the verdict"
      : `passed before: \`${passed[part] ?? ""}\``;
  const rows = gatedJobs.flatMap(([id, { parts }]) =>
    parts.map((part) => {
      const runs = jobs[id]?.some((entry) => entry.id === part.id);
      return `| ${id} (${part.name}) | ${runs ? "runs" : leftOut(part.id)} |`;
    }),
  );
  return [
    full ? "Everything runs, built from nothing." : "What passed before with the same content is left out.",
    `Built or fetched for others by: ${builds.join(", ") || "nobody"}.`,
    "",
    "| Job | This run |",
    "| --- | --- |",
    ...rows,
    "",
  ].join("\n");
}
