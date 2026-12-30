import { execFile } from "node:child_process";
import { promisify } from "node:util";

/**
 * Makes an item hidden where the system says it by a mark (Windows). Elsewhere its name has to say it: it starts with a
 * dot.
 */
export async function hideItem(path: string): Promise<void> {
  if (process.platform === "win32") await promisify(execFile)("attrib", ["+h", path]);
}
