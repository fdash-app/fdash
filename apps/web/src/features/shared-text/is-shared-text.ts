import { sharedTextTrial } from "../../infrastructure/shared-text-trial.ts";

const TEXT_VIEWER = "text-viewer.text";

/** Whether fdash draws this viewer itself, with the logic it shares with the native app (a trial, ADR-0058). */
export const isSharedText = (viewerId: string): boolean => viewerId === TEXT_VIEWER && sharedTextTrial();
