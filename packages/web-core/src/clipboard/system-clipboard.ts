/**
 * The clipboard of the computer (ADR-0063), where the platform has one: files copied in fdash paste in other
 * programs and the other way round. Nothing is remembered beside it and fdash does not read it to know what to
 * offer: Paste is offered always, and nothing waits with the jobs.
 */
import type { VfsPathDto } from "@fdash-app/contracts";
import type { ClipboardActions, ClipboardMode } from "./clipboard-actions.ts";

export interface SystemClipboardCalls {
  /** Puts `sources` into the computer's clipboard, in place of what it held. */
  readonly write: (mode: ClipboardMode, sources: readonly VfsPathDto[]) => void | Promise<void>;
  /** Pastes what the computer's clipboard holds into `targetDir`. */
  readonly paste: (targetDir: VfsPathDto) => void | Promise<void>;
}

export function systemClipboard(calls: SystemClipboardCalls): ClipboardActions {
  return {
    copy: (sources) => calls.write("copy", sources),
    cut: (sources) => calls.write("cut", sources),
    canPaste: true,
    paste: calls.paste,
    // What other programs put there is not fdash's to throw away.
    canClear: false,
    clear: () => undefined,
  };
}
