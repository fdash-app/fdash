import { BUILD_JOBS, type BuildJob, buildsFor, CONSTANT_JOBS, gatedJobs } from "./gated-jobs.ts";
import type { Plan } from "./plan.ts";
import { recordName } from "./records.ts";

/** What GitHub tells about a job in `needs`. */
export type JobResults = Readonly<Record<string, { readonly result: string }>>;

/**
 * Why the run did not pass, empty when it did. A job may be skipped only when the plan has a record for each of its
 * parts, or leaves it to the build of a tag, which only a full run may; one that is not known here, or is missing, is a problem too.
 */
export function verdictProblems(results: JobResults, plan: Plan | undefined): readonly string[] {
  if (plan === undefined) return ["There is no plan, so nobody knows what had to run"];
  const problems: string[] = [];
  const known = new Set<string>();
  const expectResult = (id: string, expected: "success" | "skipped") => {
    known.add(id);
    const result = results[id]?.result ?? "missing";
    if (result !== expected) problems.push(`${id}: ${result} instead of ${expected}`);
  };

  for (const id of CONSTANT_JOBS) expectResult(id, "success");
  const needed = new Set<BuildJob>();
  for (const [id, job] of gatedJobs) {
    const runs = plan.jobs[id] ?? [];
    for (const part of job.parts) {
      if (runs.some((entry) => entry.id === part.id)) {
        for (const build of buildsFor(job, part)) needed.add(build);
        continue;
      }
      const isLeft = part.leftToTags === true && plan.leftToTags.includes(part.id);
      const hasRecord = plan.passed[part.id]?.startsWith(recordName(part.id, "")) === true;
      if (plan.full ? !isLeft : !hasRecord)
        problems.push(`${id}: ${part.name} was left out without a record of a pass`);
    }
    expectResult(id, runs.length > 0 ? "success" : "skipped");
  }
  for (const id of BUILD_JOBS) expectResult(id, needed.has(id) ? "success" : "skipped");
  for (const id of Object.keys(results))
    if (!known.has(id)) problems.push(`${id}: a job that tooling/ci/src/gated-jobs.ts does not know`);
  return problems;
}
