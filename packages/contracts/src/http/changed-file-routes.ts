import {
  AddChangedStepsRequestSchema,
  CHANGED_FILE_BODY_LIMIT_BYTES,
  ChangedFileContentSchema,
  ChangedFileSchema,
  ChangedFilesSchema,
  ChangedStepsAddedSchema,
  ClaimChangedFileRequestSchema,
  DiscardChangedFileQuery,
  KeepChangedFileRequestSchema,
  SaveChangedFileRequestSchema,
  SaveChangedFileResponseSchema,
} from "./changed-files.ts";
import { IdParams, type RouteContract } from "./route.ts";

/**
 * Changed files that fdash keeps (ADR-0061, API 7.1.0): a copy of the original and numbered steps, for one user and one view at a time.
 * The file on the disk changes only by the job of a save. A refusal changes nothing; `CONFLICT` says why in `details.reason`:
 *
 * - `changed`: the file on the disk is not the one that the steps begin from. `details.sha256` is what it is now, if it is not too large.
 * - `alreadyChanged`: changes of the file are kept already, those of `details.id`.
 * - `claimed`: another view has the claim now.
 * - `stepMissing`: a step is left out, `details.lastStep` is the last one that is kept. `stepDiffers`: another step has that number.
 * - `saving`: a save has not ended yet.
 *
 * `VALIDATION_ERROR` with `details.reason` `tooLarge` (the file or the text) or `tooManySteps` is a limit.
 */
export const changedFileRoutes = {
  /** Those of the user, the last one changed first. */
  listChangedFiles: { method: "GET", path: "/changed-files", response: ChangedFilesSchema, mutating: false },
  /**
   * Begins to keep a file, with its first steps. The core reads the file and refuses when it is another one. The same request once more, by the same view,
   * answers what is kept already and adds the steps that are not there.
   */
  keepChangedFile: {
    method: "POST",
    path: "/changed-files",
    body: KeepChangedFileRequestSchema,
    response: ChangedFileSchema,
    mutating: true,
    bodyLimitBytes: CHANGED_FILE_BODY_LIMIT_BYTES,
  },
  getChangedFile: {
    method: "GET",
    path: "/changed-files/:id",
    params: IdParams,
    response: ChangedFileContentSchema,
    mutating: false,
  },
  /** The bytes that the steps begin from. A save may come in between: whoever read them compares the digest with `original`. */
  changedFileOriginal: {
    method: "GET",
    path: "/changed-files/:id/original",
    params: IdParams,
    response: null,
    mutating: false,
    streaming: "response",
  },
  /** Gives the claim to the view; the one before is refused from now on. */
  claimChangedFile: {
    method: "POST",
    path: "/changed-files/:id/claim",
    params: IdParams,
    body: ClaimChangedFileRequestSchema,
    response: ChangedFileSchema,
    mutating: true,
  },
  /** Adds steps, all of them or none. One that is there already is passed over, so a request may be repeated. */
  addChangedSteps: {
    method: "POST",
    path: "/changed-files/:id/steps",
    params: IdParams,
    body: AddChangedStepsRequestSchema,
    response: ChangedStepsAddedSchema,
    mutating: true,
    bodyLimitBytes: CHANGED_FILE_BODY_LIMIT_BYTES,
  },
  /** Saves the text up to a step. Repeated while that save has not ended, it answers the same job or plan. */
  saveChangedFile: {
    method: "POST",
    path: "/changed-files/:id/save",
    params: IdParams,
    body: SaveChangedFileRequestSchema,
    response: SaveChangedFileResponseSchema,
    mutating: true,
  },
  discardChangedFile: {
    method: "DELETE",
    path: "/changed-files/:id",
    params: IdParams,
    query: DiscardChangedFileQuery,
    response: null,
    mutating: true,
  },
} as const satisfies Record<string, RouteContract>;
