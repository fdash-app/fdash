import { delimiter, sep } from "node:path/posix";

/** What fdash, its AppImage and Electron put into the environment, which a started program must not see. */
const OWN = new Set([
  "LD_LIBRARY_PATH",
  "APPDIR",
  "APPIMAGE",
  "ARGV0",
  "OWD",
  "CHROME_DESKTOP",
  "ORIGINAL_XDG_CURRENT_DESKTOP",
]);
const OWN_PREFIXES = ["FDASH_", "ELECTRON_"];

/**
 * The environment of a program fdash starts on Linux: this process's without what is fdash's own.
 * An AppImage also adds folders of its own to lists such as `PATH`; those entries go too.
 */
export function programEnvironment(
  env: Readonly<Record<string, string | undefined>>,
): Record<string, string> {
  const { APPDIR: appDir, ORIGINAL_XDG_CURRENT_DESKTOP: desktop } = env;
  const inApp = (entry: string) =>
    appDir !== undefined && appDir !== "" && (entry === appDir || entry.startsWith(`${appDir}${sep}`));
  const kept: Record<string, string> = {};
  for (const [name, value] of Object.entries(env)) {
    if (value === undefined || OWN.has(name) || OWN_PREFIXES.some((prefix) => name.startsWith(prefix)))
      continue;
    const entries = value.split(delimiter);
    const others = entries.filter((entry) => !inApp(entry));
    if (others.length === entries.length) kept[name] = value;
    else if (others.length > 0) kept[name] = others.join(delimiter);
  }
  // Electron changes it for itself and keeps the user's beside it.
  if (desktop !== undefined) kept.XDG_CURRENT_DESKTOP = desktop;
  return kept;
}
