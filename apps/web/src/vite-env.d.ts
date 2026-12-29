interface ImportMetaEnv {
  /** Build version baked in at build time; must equal the server's `FDASH_VERSION` (C3). */
  readonly VITE_FDASH_BUILD?: string;
  /** The commit it was built from, where the build knows it. */
  readonly VITE_FDASH_COMMIT?: string;
}

interface ImportMeta {
  readonly env: ImportMetaEnv;
}
