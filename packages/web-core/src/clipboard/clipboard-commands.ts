/**
 * Clipboard commands (brief 11.4 and 11.5): Ctrl+C, Ctrl+X, Ctrl+V and clearing the clipboard.
 * They decide what is copied and where it is pasted; the clipboard itself is
 * {@link ClipboardActions}. A waiting job's own Start and Discard buttons are `job.start` and
 * `job.discard` (`jobs/start-job.ts`).
 */
import type { Command } from "../commands/command-registry.ts";
import { actionItems, type FileContext } from "../commands/file-commands.ts";
import { writableActiveFolder } from "../targets/writable-location.ts";
import type { ClipboardActions, ClipboardMode } from "./clipboard-actions.ts";

export interface ClipboardContext extends FileContext {
  readonly clipboard: ClipboardActions;
}

type ClipboardCommand = Command<ClipboardContext>;

function toClipboard(mode: ClipboardMode, id: string, titleKey: string): ClipboardCommand {
  return {
    id,
    titleKey,
    icon: mode,
    isEnabled: (context) =>
      actionItems(context).length > 0 && (mode === "copy" || writableActiveFolder(context) !== null),
    run: async (context) => {
      await context.clipboard[mode](actionItems(context).map((item) => item.path));
    },
  };
}

/** Pastes the clipboard into the folder of the active tab. */
const PASTE_COMMAND: ClipboardCommand = {
  id: "clipboard.paste",
  titleKey: "commands.clipboard.paste",
  icon: "paste",
  isEnabled: (context) => context.clipboard.canPaste && writableActiveFolder(context) !== null,
  run: async (context) => {
    const targetDir = writableActiveFolder(context);
    if (targetDir !== null) await context.clipboard.paste(targetDir);
  },
};

export const CLIPBOARD_COMMANDS: readonly ClipboardCommand[] = [
  toClipboard("copy", "clipboard.copy", "commands.clipboard.copy"),
  toClipboard("cut", "clipboard.cut", "commands.clipboard.cut"),
  PASTE_COMMAND,
  {
    id: "clipboard.clear",
    titleKey: "commands.clipboard.clear",
    icon: "discard",
    isEnabled: (context) => context.clipboard.canPaste,
    run: async (context) => {
      await context.clipboard.clear();
    },
  },
];
