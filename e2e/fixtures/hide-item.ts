import { execFileSync } from "node:child_process";

/**
 * Makes an item hidden where the system says it by a mark (Windows). Elsewhere its name has to say it: it starts with a
 * dot.
 */
export function hideItem(path: string): void {
  if (process.platform === "win32") execFileSync("attrib", ["+h", path]);
}
