import { IdParams, type RouteContract } from "../../http/route.ts";
import { UndoPreviewSchema } from "./undo-dto.ts";

/** Undo of finished jobs (ADR-0055, API 6.4.0; part of `routes`). */
export const undoRoutes = {
  /**
   * Looks at what a finished job left and answers a pending plan that takes it back, with everything that stays as it
   * is and why. Changes nothing: `submitJob` with the plan starts the undo, a job of its own whose `undoes` names this
   * one. Refused with `details.reason`: `notEnded` (`INVALID_TRANSITION`: also an interrupted job, which is resumed or
   * cancelled first), `retried` (`CONFLICT`: undo its retry), `undoRunning` (`CONFLICT`: an undo of
   * it has not ended; `submitJob` and `retryJob` of a second one refuse with it too), `nothingToUndo`, `noRecords`, `tooLarge` (`UNSUPPORTED`) and
   * `otherDisk` (`IO_ERROR`).
   */
  undoJob: {
    method: "POST",
    path: "/jobs/:id/undo",
    params: IdParams,
    response: UndoPreviewSchema,
    mutating: true,
  },
} as const satisfies Record<string, RouteContract>;
