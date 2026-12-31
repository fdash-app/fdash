/**
 * The storage of a core that a tool or a test starts: folders and nothing else. **A core without `FDASH_STORAGE`
 * shows every drive of the machine**, so whatever starts one takes the variable from here (docs/testing.md
 * "Storage of a test core").
 */
export interface StorageFolder {
  readonly id: string;
  readonly dir: string;
  readonly readOnly?: boolean;
  /** Declares that it takes only names Windows does. */
  readonly windowsNames?: boolean;
}

/** The environment variables that give a core these folders; no folder gives it nothing, never the drives. */
export function storageEnv(folders: readonly StorageFolder[]): { readonly FDASH_STORAGE: string } {
  const list = folders.map(({ id, dir, readOnly, windowsNames }) => {
    if (dir.includes(",")) throw new Error(`A folder of a test core must have no comma: ${dir}`);
    return `${id}=${dir}:${readOnly === true ? "ro" : "rw"}${windowsNames === true ? ":windows" : ""}`;
  });
  return { FDASH_STORAGE: list.join(",") };
}
