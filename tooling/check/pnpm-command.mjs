/**
 * How to start the pnpm that runs this script, without a shell: `[executable, ...leading args]`.
 * On Windows `pnpm` on the PATH is a `.cmd` shim that `spawn` cannot start, so the program behind
 * it is taken from `npm_execpath`, which pnpm sets for every script. A script started with `node`
 * alone has none there and says so, as `spawn` would only fail without a word.
 * @returns {[string, ...string[]]}
 */
export function pnpmCommand() {
  // biome-ignore lint/suspicious/noUndeclaredEnvVars: which pnpm runs the script never changes a cached result.
  const program = process.env.npm_execpath;
  if (process.platform !== "win32") return ["pnpm"];
  if (program === undefined) {
    throw new Error(
      "Start this script with pnpm (pnpm check, pnpm check:module-removal <name>, ...), not with node",
    );
  }
  return /\.[cm]?js$/.test(program) ? [process.execPath, program] : [program];
}
