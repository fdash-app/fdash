/** What a build that jobs share holds: the archive in its artifact, and the files that must be in that archive. */
export interface BuiltFiles {
  readonly archive: string;
  /** Paths in the archive; one with "/" at its end is a folder that must hold a file. */
  readonly files: readonly string[];
}

const COMPONENTS = "node_modules/.cache/fdash-plugins/components/";
const TEXT_LOGIC = ["text-logic", "text-edit-logic"].map(
  (name) => `node_modules/.cache/fdash-text-logic/${name}.wasm`,
);

/**
 * The debug build of tooling/conformance/src/build-core.ts. The worker with bad disks is not listed: only the conformance
 * suite names its folder.
 */
const core = (suffix: string): BuiltFiles => ({
  archive: "core.tar",
  files: [`rust/target/debug/fdash-server${suffix}`, COMPONENTS, ...TEXT_LOGIC],
});

const releaseCore = (...executables: readonly string[]): BuiltFiles => ({
  archive: "core.tar",
  files: executables.map((name) => `rust/target/ship/release/${name}`),
});

/** By the name of the artifact (.github/actions/build-core and build-release-files). */
const BUILT: Readonly<Record<string, BuiltFiles>> = {
  "core-Linux": core(""),
  "core-Windows": core(".exe"),
  "release-core-Linux-X64": releaseCore("fdash-server"),
  "release-core-Linux-ARM64": releaseCore("fdash-server"),
  "release-core-Windows-X64": releaseCore("fdash-server.exe", "fdash-clipboard.exe"),
  "release-shared": {
    archive: "shared.tar",
    files: [COMPONENTS, ...TEXT_LOGIC, "node_modules/.cache/fdash-licences/"],
  },
};

export function builtFiles(name: string): BuiltFiles {
  const built = BUILT[name];
  if (built === undefined) throw new Error(`Nobody says what ${name} holds`);
  return built;
}

/** The files that the listing of an archive (`tar -tf`) lacks. */
export function missingFiles({ files }: BuiltFiles, listing: readonly string[]): readonly string[] {
  const entries = listing.map((entry) => entry.replace(/^(\.?\/)+/, ""));
  return files.filter((file) =>
    file.endsWith("/")
      ? !entries.some((entry) => entry.startsWith(file) && !entry.endsWith("/"))
      : !entries.includes(file),
  );
}
