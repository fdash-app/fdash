/** What the core refuses of a changed file, as the text has to tell it apart. */
import { errorReason } from "../errors/error-reason.ts";
import type { ClientResult, CoreClientError } from "../ports/core-client.ts";

export type Refusal =
  /** The core was not reached, or not understood: once more later. */
  | { readonly is: "away" }
  /** Nothing is kept with this id, or the file is not there. */
  | { readonly is: "missing" }
  /** The file on the disk is not the one that the steps begin from. */
  | { readonly is: "changed" }
  /** Another view has the claim. */
  | { readonly is: "claimed" }
  /** Another view keeps changes of the file already. */
  | { readonly is: "alreadyChanged"; readonly id: string }
  /** The steps do not follow those that are kept: one in the place of all does. */
  | { readonly is: "misfit" }
  /** They are more than what is kept of a file. */
  | { readonly is: "tooManySteps" }
  | { readonly is: "tooLarge" }
  /** What the core keeps is not the text that the page shows. */
  | { readonly is: "textDiffers"; readonly why: string }
  /** A save has not ended. */
  | { readonly is: "saving" }
  /** `isReadOnly`: nothing can be written there. */
  | { readonly is: "refused"; readonly why: string; readonly isReadOnly?: true };

const MISFITS: ReadonlySet<unknown> = new Set(["stepMissing", "stepDiffers"]);

const READ_ONLY: ReadonlySet<unknown> = new Set(["ROOT_READ_ONLY", "PERMISSION_DENIED"]);

/** The first thing that is wrong with a plan. That it is not valid tells nobody anything. */
function issueOf(issues: unknown): string | undefined {
  const first: unknown = Array.isArray(issues) ? issues[0] : undefined;
  const said = typeof first === "object" && first !== null && "message" in first ? first.message : undefined;
  return typeof said === "string" ? said : undefined;
}

function refusalOf(error: CoreClientError): Refusal {
  if (error.kind !== "api") return { is: "away" };
  const { code, message, details } = error;
  const reason = details?.reason;
  if (code === "NOT_FOUND") return { is: "missing" };
  if (MISFITS.has(reason)) return { is: "misfit" };
  if (reason === "textDiffers") return { is: reason, why: message };
  if (reason === "alreadyChanged" && typeof details?.id === "string")
    return { is: "alreadyChanged", id: details.id };
  if (reason === "tooLarge" || reason === "tooManySteps") return { is: reason };
  if (reason === "changed" || reason === "claimed" || reason === "saving") return { is: reason };
  if (READ_ONLY.has(errorReason(error))) return { is: "refused", why: message, isReadOnly: true };
  return { is: "refused", why: issueOf(details?.issues) ?? message };
}

export type Answer<T> = { readonly value: T } | { readonly refusal: Refusal };

export async function answered<T>(call: Promise<ClientResult<T>>): Promise<Answer<T>> {
  const result = await call;
  return result.ok ? { value: result.value } : { refusal: refusalOf(result.error) };
}
