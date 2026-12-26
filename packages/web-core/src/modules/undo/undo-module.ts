import type { CoreModule } from "../core-module.ts";
import { undoCommands } from "./undo-commands.ts";
import { canUndo } from "./undo-state.ts";

/**
 * Undo as a module (ADR-0031, ADR-0055): the glyph at the start of the tile of a job that can be undone (on the chip that
 * stays for a moment after success it is the message after the job), a text button on its row where another glyph
 * stands at the start (Retry of a failed job), and a button on its outcome card.
 */
export const UNDO_MODULE: CoreModule = {
  id: "undo",
  keymap: { "job.undoLast": ["Ctrl+Z"] },
  jobActions: [
    {
      commandId: "job.undo",
      textKey: "undo.undo",
      labelKey: "undo.undoJob",
      lead: { applies: canUndo, icon: "undo", tone: "accent" },
      row: true,
      card: true,
    },
  ],
  commands: undoCommands,
};
