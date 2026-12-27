import type { JobDto, UndoPreviewDto } from "@fdash-app/contracts";

/** The dialog of one undo: the core looks at the files, it refused to, or what it found. */
export interface ShownUndo {
  /** The job to be taken back. */
  readonly job: JobDto;
  /** The user asked for the last job, and this newer one cannot be undone. */
  readonly passed?: JobDto | undefined;
  readonly step:
    | { readonly kind: "looking" }
    | { readonly kind: "refused"; readonly reason: string }
    | {
        readonly kind: "preview";
        readonly preview: UndoPreviewDto;
        /** The button was pressed and the core has not answered yet. */
        readonly sending: boolean;
        /** Why the core refused the last try. */
        readonly refusal: string | null;
      };
}

/** What the dialog does through the module's runtime. */
export interface UndoDialogActions {
  close(): void;
  /** Starts the undo without the steps at the indexes `excluded`. */
  confirm(excluded: readonly number[]): void;
}
