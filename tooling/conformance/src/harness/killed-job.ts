import type { JobDto } from "@fdash-app/contracts";
import type { TestedCore } from "./core.ts";
import { jobIn, resume, retry, stopped, succeeded } from "./requests.ts";
import type { StopPoint } from "./worker-disk.ts";

export type Victim = "server" | "worker";

/**
 * Starts a job, lets it run to `point` and kills its worker or the server there; answers its id, or none when it ended
 * before.
 */
export async function killAt(
  core: TestedCore,
  point: StopPoint,
  victim: Victim,
  start: () => Promise<JobDto>,
  faults?: Readonly<Record<string, string>>,
): Promise<string | undefined> {
  await core.disk.holdAt(point, faults);
  const { id } = await start();
  const held = core.disk.untilHeld().then(() => "held");
  const ended = stopped(core, id).then(() => "ended");
  // The one that loses waits until its time is up, and nobody asks it any more.
  for (const waiting of [held, ended]) waiting.catch(() => undefined);
  const first = await Promise.race([held, ended]);
  if (first === "ended") {
    await core.disk.setFaults(faults);
    return undefined;
  }
  if (victim === "server") await core.kill();
  await core.disk.killHeld();
  await core.disk.setFaults(faults);
  if (victim === "server") await core.startAgain();
  await jobIn(core, id, victim === "server" ? "interrupted" : "failed");
  return id;
}

/** Lets a killed job go on as its user would: resumed after a server, retried after a worker. */
export async function goOn(core: TestedCore, id: string, victim: Victim): Promise<JobDto> {
  const next = victim === "server" ? await resume(core, id) : await retry(core, id);
  const job = await stopped(core, next.id);
  succeeded(job);
  return job;
}
