/**
 * The folder of the user's data inside the system's one for applications. A package names it in its `package.json`, so a beta
 * keeps away from the data of the released app (`tooling/release/src/app-identity.ts`).
 */
export function dataFolderOf(manifest: unknown): string {
  if (typeof manifest === "object" && manifest !== null && "dataFolder" in manifest) {
    const { dataFolder } = manifest;
    if (typeof dataFolder === "string" && /^[a-z][a-z-]*$/.test(dataFolder)) return dataFolder;
  }
  // Not the folder of the released app: whoever packaged this forgot to say whose data it may open.
  throw new Error("The package does not name its data folder");
}
