/** An item as the core tells where it is. */
export interface SystemItem {
  readonly osPath: string;
  readonly kind: "file" | "folder";
  /** A program the system starts itself; never on Windows. */
  readonly mayRun: boolean;
}

/** Why the system did not do it. */
export type SystemFailure = "noDefaultProgram" | "refused";

/**
 * What the desktop app asks of the system, with one implementation for each system
 * (`system-actions-of.ts` chooses). Each call takes one path as it is: no command line is ever put
 * together from a name.
 */
export interface SystemActions {
  /** Opens the item as a double click does, or starts it when it is a program. */
  open(item: SystemItem): Promise<SystemFailure | undefined>;
  /** Shows the item in the file manager, marked where the desktop can. */
  reveal(item: SystemItem): Promise<SystemFailure | undefined>;
}

/** The calls of Electron's `shell` that the implementations use. */
export interface ElectronShell {
  openPath(path: string): Promise<string>;
  showItemInFolder(path: string): void;
}
