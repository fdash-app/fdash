/**
 * A text with paths as the app under test shows them: its core runs on this system, and one on Windows writes `\` for
 * `/` in the paths of configured roots (`docs/architecture/addresses.md`). Only for texts whose every `/` is a path's.
 */
export function shown(text: string): string {
  return process.platform === "win32" ? text.replaceAll("/", "\\") : text;
}
