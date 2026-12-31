/**
 * The clipboard as the commands and the shell know it (brief 11.5), whichever clipboard it is. Code
 * outside this folder and `apps/web/src/features/clipboard`, which chooses one, never asks which
 * (`clipboard-kinds.test.ts`).
 */
import type { VfsPathDto } from "@fdash-app/contracts";

export type ClipboardMode = "copy" | "cut";

export interface ClipboardActions {
  /** Takes `sources` to be copied, in place of what the clipboard held. */
  readonly copy: (sources: readonly VfsPathDto[]) => void | Promise<void>;
  /** Takes `sources` to be moved, in place of what the clipboard held. */
  readonly cut: (sources: readonly VfsPathDto[]) => void | Promise<void>;
  /** Whether Paste can be offered. */
  readonly canPaste: boolean;
  readonly paste: (targetDir: VfsPathDto) => void | Promise<void>;
  /** Whether fdash holds something that Clear throws away. */
  readonly canClear: boolean;
  readonly clear: () => void | Promise<void>;
}
