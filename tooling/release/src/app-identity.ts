/**
 * What an installed desktop app is to the system it is installed on. The app of a release and that of a beta differ in all of
 * it, so they stand side by side: neither replaces the other or opens its data, which a newer format would move aside.
 */
export interface AppIdentity {
  /** The package of Debian, the executable on Linux, and the beginning of the names of the files. */
  readonly packageName: string;
  /** What the user sees: the entry in the menu, the shortcut, the list of installed programs, the folder of the program. */
  readonly productName: string;
  /** Of it the installer of Windows makes the key under which it finds an earlier installation. */
  readonly appId: string;
  readonly windowsExecutable: string;
  /** Links a window to its entry in the menu on Linux. */
  readonly desktopName: string;
  /** Holds the user's data, in the system's folder for it, and with it the lock that lets one instance run. */
  readonly dataFolder: string;
}

const STABLE: AppIdentity = {
  packageName: "fdash-desktop",
  productName: "fdash",
  appId: "io.github.fdash-app.fdash",
  windowsExecutable: "fdash",
  desktopName: "fdash.desktop",
  dataFolder: "fdash",
};

const BETA: AppIdentity = {
  packageName: "fdash-beta",
  productName: "fdash beta",
  appId: "io.github.fdash-app.fdash-beta",
  windowsExecutable: "fdash-beta",
  desktopName: "fdash-beta.desktop",
  dataFolder: "fdash-beta",
};

/**
 * The one place that decides it, when the app is staged for packaging (`tooling/desktop/stage-desktop.mjs`). The packaging and the
 * app itself read what is written into its `package.json`.
 */
export const appIdentity = (channel: "stable" | "beta"): AppIdentity => (channel === "beta" ? BETA : STABLE);
