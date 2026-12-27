import { join } from "node:path";
import { DatabaseSync } from "node:sqlite";
import type { TestedCore } from "./core.ts";

/**
 * Makes finished jobs what no case can make in good time: `marked` 0, as those that ran before fdash kept what an undo
 * needs, or with `steps` more done steps. The core is down meanwhile, because only it writes to its database.
 */
export async function ageJobs(
  core: TestedCore,
  changes: readonly { readonly id: string; readonly steps?: number }[],
): Promise<void> {
  await core.kill();
  const database = new DatabaseSync(join(core.config, "fdash.db"));
  try {
    for (const { id, steps } of changes) {
      if (steps === undefined) {
        database.prepare("UPDATE jobs SET marked = 0 WHERE id = ?").run(id);
        continue;
      }
      database
        .prepare(
          `WITH RECURSIVE more (n) AS (SELECT 1 UNION ALL SELECT n + 1 FROM more WHERE n < ?)
           INSERT INTO job_steps (job_id, seq, ref, operation_index, status, bytes)
           SELECT ?, 1000 + n, '0/' || n, 0, 'done', 0 FROM more`,
        )
        .run(steps, id);
    }
  } finally {
    database.close();
  }
  await core.startAgain();
}
