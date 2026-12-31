import type { ClipboardLinkHelperMessage } from "@fdash-app/contracts";

type Content = Extract<ClipboardLinkHelperMessage, { type: "clipboard.content" }>;

/**
 * The files in the system's clipboard: paths of the system, copy or cut, and fdash's own record beside them
 * (ADR-0063). Only the app reads and writes them; no page sees a path of the system or the record.
 */
export interface ClipboardFiles {
  readonly mode: Content["mode"];
  readonly paths: readonly string[];
  readonly record?: string;
}

/** `busy`: another program holds the clipboard; `tooLarge`: it holds more than fdash takes. */
export type ClipboardFailure = "busy" | "tooLarge" | "failed";

/** What was read, and the state of the clipboard at that moment, for {@link SystemClipboard.clear}. */
type ClipboardRead =
  | { readonly ok: true; readonly files: ClipboardFiles; readonly token: number }
  | { readonly ok: false; readonly reason: ClipboardFailure };

/** What the desktop app asks of the system's clipboard, with one implementation for each system that has one. */
export interface SystemClipboard {
  /** Replaces what the clipboard holds. */
  write(files: ClipboardFiles & { readonly record: string }): Promise<ClipboardFailure | undefined>;
  read(): Promise<ClipboardRead>;
  /** Empties the clipboard if it is still in the state `token`. */
  clear(token: number): Promise<ClipboardFailure | undefined>;
  /** Ends what serves it; the files stay in the clipboard. */
  dispose(): void;
}
