import type { UndoPreviewDto } from "@fdash-app/contracts";
import type { CoreClientError, PathStyle, UndoOutcome } from "@fdash-app/web-core";
import type { TFunction } from "i18next";
import { errorText } from "../../features/errors/error-text.ts";
import { operationText } from "../../ui/plan-texts.ts";
import { UNDO_STRINGS } from "./undo-strings.ts";

type Operation = NonNullable<UndoPreviewDto["plan"]>["operations"][number];

/** One step of the undo in words: what goes where, or what is removed. */
export function stepText(t: TFunction, paths: PathStyle, operation: Operation): string {
  return operation.type === "delete"
    ? t("undo.remove", { path: paths.text(operation.path) })
    : operationText(t, paths, operation);
}

/** Why an item stays; a reason of a later core reads as "cannot tell". */
export function reasonText(t: TFunction, reason: string): string {
  const known = Object.hasOwn(UNDO_STRINGS.undo.reason, reason);
  return t(`undo.reason.${known ? reason : "uncertain"}`);
}

/** What a finished undo did ("4 of 6 items went back"), or what was done again. */
export function outcomeText(t: TFunction, { done, total }: UndoOutcome, kind: "undo" | "redo"): string {
  return total === undefined
    ? t(`undo.did.${kind}`, { count: done })
    : t(`undo.did.${kind}Of`, { count: total, done });
}

/** Why the core refused to look at the job or to start the undo. */
export function refusalText(t: TFunction, error: CoreClientError): string {
  const reason = error.kind === "api" ? error.details?.reason : undefined;
  return typeof reason === "string" && Object.hasOwn(UNDO_STRINGS.undo.refused, reason)
    ? t(`undo.refused.${reason}`)
    : errorText(t, error);
}
