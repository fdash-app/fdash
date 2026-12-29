/**
 * The oldest glibc that the desktop app promises for Linux (README, docs/releasing.md "Desktop line"). The core that ships
 * is linked on a newer system, which would let it ask for more without anybody noticing.
 */
export const OLDEST_GLIBC = "2.34";

/** What the linker of glibc 2.36 and newer may ask for instead of a number. */
const NEWER = { GLIBC_ABI_DT_RELR: "2.36" };

const isNewer = (version: string, than: string): boolean => {
  const [[major = 0, minor = 0], [otherMajor = 0, otherMinor = 0]] = [version, than].map((text) =>
    text.split(".").map(Number),
  ) as [number[], number[]];
  return major > otherMajor || (major === otherMajor && minor > otherMinor);
};

/**
 * The newest glibc that an executable asks for, undefined when it asks for none. Its table of names holds the version of
 * every function it takes from glibc, each a text between two zero bytes.
 */
export function neededGlibc(executable: Buffer): string | undefined {
  const versions = [...executable.toString("latin1").matchAll(/\0(GLIBC_[\w.]+)(?=\0)/g)].flatMap(
    ([, name = ""]) => {
      const known = Object.entries(NEWER).find(([each]) => each === name)?.[1];
      return known ?? /^GLIBC_(\d+\.\d+)/.exec(name)?.[1] ?? [];
    },
  );
  return versions.reduce<string | undefined>(
    (newest, each) => (newest === undefined || isNewer(each, newest) ? each : newest),
    undefined,
  );
}

/** Why an executable does not run where the desktop app has to, undefined when it does. */
export function glibcProblem(name: string, executable: Buffer): string | undefined {
  const needed = neededGlibc(executable);
  return needed !== undefined && isNewer(needed, OLDEST_GLIBC)
    ? `${name} needs glibc ${needed}, newer than the promised ${OLDEST_GLIBC}`
    : undefined;
}
