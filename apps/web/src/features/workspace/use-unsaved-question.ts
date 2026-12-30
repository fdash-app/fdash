import type { UnsavedQuestion } from "@fdash-app/web-core";
import { useSyncExternalStore } from "react";
import type { WorkspaceStore } from "./workspace-store.ts";

/** What the user is asked before tabs with unsaved changes close; `null` when nothing is asked. */
export function useUnsavedQuestion({ unsaved }: Pick<WorkspaceStore, "unsaved">): UnsavedQuestion | null {
  return useSyncExternalStore(unsaved.subscribe, unsaved.question);
}
