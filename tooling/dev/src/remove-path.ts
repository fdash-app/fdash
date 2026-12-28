import { rm } from "node:fs/promises";

/**
 * Removes a folder or file, there or not. On Windows a worker or plugin host ends a moment after its server and keeps its program and the
 * folder it runs in until then, and a virus scanner holds a new file for a moment: it is tried again for about five seconds.
 */
export async function removePath(path: string): Promise<void> {
  await rm(path, { recursive: true, force: true, maxRetries: 10, retryDelay: 100 });
}
