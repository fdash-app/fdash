/** Lets go of changes that the core keeps. */
import type { ChangedFileDto } from "@fdash-app/contracts";
import { type Answer, answered, type Refusal } from "./core-answers.ts";
import type { ChangedTextDeps } from "./ports.ts";

interface Discarded {
  readonly id: string;
  /** Only when nobody else went on with it. */
  readonly claim: string;
  /** The last step that was seen: later ones are not discarded. */
  readonly lastStep?: number;
}

/** Nothing being there any more is as good. */
export async function discard(
  client: ChangedTextDeps["client"],
  { id, claim, lastStep }: Discarded,
  options?: Parameters<ChangedTextDeps["client"]["discardChangedFile"]>[1],
): Promise<Refusal | undefined> {
  const query = { claim, ...(lastStep === undefined ? {} : { lastStep: String(lastStep) }) };
  const dropped: Answer<unknown> = await answered(
    client.discardChangedFile({ params: { id }, query }, options),
  );
  return "refusal" in dropped && dropped.refusal.is !== "missing" ? dropped.refusal : undefined;
}

/** What another time or view left: when somebody went on with it, their text is shown and asked about once more. */
export const discardSeen = (client: ChangedTextDeps["client"], { id, claim, lastStep }: ChangedFileDto) =>
  discard(client, { id, claim: claim.id, lastStep });
