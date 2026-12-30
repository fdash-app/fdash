/** How a text that is edited stands with the core, the file on the disk and other views, and what is to be said of that. */
import { CHANGED_TEXT_MAX_BYTES, type ChangedFileDto, type NotSavedReasonDto } from "@fdash-app/contracts";
import type { RescuedText } from "./ports.ts";
import type { TextInHand } from "./text-in-hand.ts";
import type { TextNotice } from "./text-notice.ts";

/** Changes that the core keeps for this view. */
export interface KeptHere {
  readonly id: string;
  readonly claim: string;
}

/** Somebody else decided something about the file, and the user has to say what becomes of their own text. */
export type Stop =
  | { readonly is: "changed"; readonly bytes: Uint8Array | undefined }
  | { readonly is: "taken"; readonly id: string }
  | { readonly is: "discarded" };

export class TextStanding {
  readonly #hand: TextInHand;
  state: "opening" | "failed" | "tooLarge" | "readOnly" | "watching" | "editing" = "opening";
  kept: KeptHere | undefined;
  /** The kept changes whose place the next request takes. `isOther`: they may be of another view, so the numbers of their steps say nothing here. */
  replaces: (KeptHere & { readonly isOther?: true }) | undefined;
  /** The file has the text up to this step, which another program wrote and the core has not noted. */
  unnoted: number | undefined;
  /** Changes that another view made, or this one at another time. */
  watched:
    | { readonly file: ChangedFileDto; readonly isElsewhere: boolean; readonly isReadOnly: boolean }
    | undefined;
  /** The id of the changes of the file, which may have another path than the one that was opened. */
  known: string | undefined;
  /** Another view took the file from this one: it is not taken back unasked. */
  isTaken = false;
  stop: Stop | undefined;
  /** Why the core does not do what was asked; without a reason it was not reached. */
  trouble: { readonly why: string | undefined } | undefined;
  notSaved: { readonly reason: NotSavedReasonDto; readonly why?: string } | undefined;
  /** The file is not on the disk any more. */
  isGone = false;
  /** The changes that are kept of the file are those of an editor of bytes, which nobody reads as text. */
  isOfBytes = false;
  /** The logic threw, and is of no use any more. */
  isBroken = false;
  /** The user gave the text up, which is done as soon as the core says so. Until then nothing can be typed. */
  isDropping = false;
  /** What they saw of another time or view when they gave it up. */
  givenUp: ChangedFileDto | undefined;
  /** Typed before this view was there, and not in its text yet. */
  rescued: RescuedText | undefined;

  constructor(hand: TextInHand) {
    this.#hand = hand;
  }

  /** The file has another text. */
  get isUnsaved(): boolean {
    if (this.rescued !== undefined) return true;
    const isChanged = this.#hand.edited?.isChanged === true;
    return this.isBroken ? isChanged || this.#hand.isUntaken : this.state === "editing" && isChanged;
  }

  /** The core has all that is unsaved. */
  get isKept(): boolean {
    if (!this.isUnsaved) return true;
    const isAllSent = !this.#hand.hasUnsent && !this.#hand.isUntaken && !this.isLacking;
    return this.kept !== undefined && this.rescued === undefined && isAllSent;
  }

  /** What was typed, for the view that is opened in the place of this one after its logic broke. */
  get toRescue(): RescuedText | undefined {
    if (this.rescued !== undefined || !this.isBroken || !this.isUnsaved) return this.rescued;
    return { text: this.#hand.text, saved: this.#hand.edited?.saved ?? "" };
  }

  /** Whether a save has what the user sees: else it would lose letters, or be refused. */
  get canSave(): boolean {
    return this.stop === undefined && !this.isTooLong && !this.isLacking && !this.isOnlyHere;
  }

  get isLacking(): boolean {
    return (this.#hand.edited?.lacking.length ?? 0) > 0;
  }

  get isTooLong(): boolean {
    return this.state === "editing" && (this.#hand.edited?.size ?? 0) > CHANGED_TEXT_MAX_BYTES;
  }

  /** The core begins only with a file that is there. */
  get isOnlyHere(): boolean {
    return this.isGone && this.kept === undefined;
  }

  /** Whether the core takes steps now. What another program wrote is no reason to stop as long as the changes are kept. */
  get canSend(): boolean {
    if (this.state !== "editing" || this.trouble !== undefined || this.isTooLong || this.isOnlyHere)
      return false;
    return this.stop === undefined || (this.stop.is === "changed" && this.kept !== undefined);
  }

  /** The most important thing there is to say. `isAway`: the core was not reached for a while. */
  notice(isAway: boolean): TextNotice | undefined {
    if (this.state === "failed" && this.isOfBytes) return { is: "ofBytes" };
    if (this.state === "failed" && this.isGone) return { is: "notThere" };
    if (this.state === "failed") return { is: "notOpened", why: this.trouble?.why };
    if (this.state === "tooLarge" || this.state === "readOnly") return { is: this.state };
    if (this.state === "opening") return isAway ? { is: "notOpened" } : undefined;
    if (this.watched !== undefined) {
      const { file, isElsewhere, isReadOnly } = this.watched;
      if (isReadOnly) return { is: "readOnly", since: file.changedAt };
      return isElsewhere ? { is: "elsewhere" } : { is: "otherTime", since: file.changedAt };
    }
    if (this.stop?.is === "changed") return { is: "changed", canKeep: this.stop.bytes !== undefined };
    if (this.stop !== undefined) return { is: this.stop.is };
    const { lacking = [], encoding = "utf-8" } = this.#hand.edited ?? {};
    if (lacking.length > 0) return { is: "lacking", letters: lacking, encoding };
    if (this.isTooLong) return { is: "tooLong" };
    if (this.isOnlyHere) return { is: "gone", canSave: false };
    if (this.trouble !== undefined) return { is: "notKept", why: this.trouble.why };
    if (isAway && this.#hand.hasUnsent) return { is: "notKept" };
    if (this.notSaved !== undefined) return { is: "notSaved", ...this.notSaved };
    return this.isGone ? { is: "gone", canSave: true } : undefined;
  }
}
