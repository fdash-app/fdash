/** What the refusals and the events of the core mean for one text. */
import { type ChangedFileEventDto, formatPathText, type VfsPathDto } from "@fdash-app/contracts";
import type { Refusal } from "./core-answers.ts";
import type { SaveWanted } from "./save-wanted.ts";
import type { TextInHand } from "./text-in-hand.ts";
import type { Stop, TextStanding } from "./text-standing.ts";

/**
 * What is to be done, the first one first: `own` keeps the user's text over another one, `load` takes the other one, `clear` lets go of
 * what is kept of a text that is the file's again.
 */
export const TASKS = ["claim", "discard", "load", "own", "clear", "open", "sync", "look"] as const;
export type Task = (typeof TASKS)[number];

/** What was asked of the core: to keep steps, to save them, or anything else. */
export type Asked = "send" | "save" | "task";

/** All there is of one text. */
export interface TextParts {
  readonly hand: TextInHand;
  readonly standing: TextStanding;
  readonly save: SaveWanted;
}

export class CoreNews {
  readonly #hand: TextInHand;
  readonly #now: TextStanding;
  readonly #save: SaveWanted;
  readonly #of: { readonly path: VfsPathDto; readonly view: string };
  readonly #ask: (task: Task) => void;

  constructor(
    { hand, standing, save }: TextParts,
    of: { readonly path: VfsPathDto; readonly view: string },
    ask: (task: Task) => void,
  ) {
    [this.#hand, this.#now, this.#save, this.#of, this.#ask] = [hand, standing, save, of, ask];
  }

  /** The core did not do something. `isHopeless`: it was asked often enough. */
  refused(refusal: Refusal, asked: Asked, isHopeless: boolean): void {
    this.#understood(refusal, asked);
    if (!isHopeless || this.#now.state !== "editing") return;
    this.notSaved({ reason: "failed" });
    if (asked !== "save") this.#now.trouble ??= { why: refusal.is };
  }

  #understood(refusal: Refusal, asked: Asked): void {
    const now = this.#now;
    switch (refusal.is) {
      case "missing":
        if (now.kept === undefined && now.state === "editing") now.isGone = true;
        now.kept = undefined;
        this.#ask("look");
        break;
      case "changed":
        // It may be the text of this page, so a save goes on once that is known.
        this.#ask("look");
        break;
      case "claimed":
        this.lost();
        break;
      case "alreadyChanged":
        now.known = refusal.id;
        this.#ask("sync");
        break;
      case "misfit":
        // Without a record of its own the steps were compared with one that is not known here.
        if (now.kept === undefined && now.replaces === undefined) this.#ask("sync");
        else this.sendAgain();
        break;
      case "tooManySteps":
        this.sendAgain();
        break;
      case "tooLarge":
        // It was too long for a moment only: the text as it is now fits.
        if (now.state === "editing" && !now.isTooLong) this.sendAgain();
        break;
      case "textDiffers":
        this.notSaved({ reason: "failed", why: refusal.why });
        this.sendAgain();
        break;
      case "refused": {
        const { why, isReadOnly = false } = refusal;
        if (asked === "save") this.notSaved(isReadOnly ? { reason: "readOnly" } : { reason: "failed", why });
        else {
          this.#save.failed();
          if (now.state === "editing") now.trouble = { why };
          else [now.state, now.trouble] = ["failed", { why }];
        }
        break;
      }
      case "away":
      case "saving":
        break;
    }
  }

  /** One step in the place of all that is kept. */
  sendAgain(): void {
    const now = this.#now;
    now.replaces = now.kept ?? now.replaces;
    [now.kept, now.unnoted] = [undefined, undefined];
    this.oneStep();
  }

  /** One step for everything since the save. It has the newest number, and a save that is wanted goes up to there. */
  oneStep(): void {
    this.#hand.sendAll();
    this.#save.renumber(this.#hand.last);
  }

  /** The file on the disk has the text as it was after this step. */
  fileHas(number: number): void {
    if (!this.#hand.isSaved(number)) return;
    this.#save.saved(number);
    this.oneStep();
  }

  heard(event: ChangedFileEventDto): void {
    const now = this.#now;
    const { file } = event;
    const own = now.kept ?? now.replaces;
    if (own?.id === file.id) {
      this.#heardOfOwn(event, own.claim, now.kept === undefined && now.replaces?.isOther === true);
      return;
    }
    const isOfFile = file.id === now.known || formatPathText(file.path) === formatPathText(this.#of.path);
    if (!isOfFile) return;
    if (now.state === "watching") this.#ask("open");
    const isBegun = event.ended === undefined && file.claim.view !== this.#of.view;
    // Another view edits what this one only shows.
    if (now.state === "editing" && isBegun && !now.isUnsaved) this.#ask("open");
  }

  #heardOfOwn(
    { file, savedUpTo, notSaved, ended }: ChangedFileEventDto,
    claim: string,
    isOther: boolean,
  ): void {
    const now = this.#now;
    // The number is one of the view that has it.
    const isCounted = file.claim.id === claim && !isOther;
    if (savedUpTo !== undefined && !isCounted) this.#ask("look");
    if (savedUpTo !== undefined && isCounted) {
      this.fileHas(savedUpTo);
      this.saved(savedUpTo);
    }
    if (notSaved !== undefined && notSaved.id === this.#save.running?.id) {
      this.notSaved({ reason: notSaved.reason });
      if (notSaved.reason === "gone") now.isGone = true;
      if (notSaved.reason === "changed") this.#ask("look");
    }
    if (ended === undefined) {
      if (file.claim.id !== claim) this.#ask("sync");
      return;
    }
    [now.kept, now.replaces, now.unnoted] = [undefined, undefined, undefined];
    this.#save.running = undefined;
    if (ended === "saved") return;
    if (ended !== "discarded") this.#ask("sync");
    else if (now.isUnsaved) this.stopped({ is: "discarded" });
    else this.#ask("open");
  }

  /** The file has the text up to this step. */
  saved(upTo: number): void {
    const now = this.#now;
    this.#save.saved(upTo);
    [now.notSaved, now.isGone] = [undefined, false];
    if (now.unnoted !== undefined && now.unnoted <= upTo) now.unnoted = undefined;
  }

  /** Nothing comes of the save that the user wants, and a notice says why. */
  notSaved(why: NonNullable<TextStanding["notSaved"]>): void {
    if (this.#save.isBusy) this.#now.notSaved = why;
    this.#save.failed();
  }

  /** The user has to say what becomes of their text, which stays in the page until then. A notice asks them. */
  stopped(stop: Stop): void {
    this.#now.stop = stop;
    this.#save.failed();
  }

  /** Another view has the claim. What it does not have of this text is only here. */
  lost(): void {
    const now = this.#now;
    const id = now.kept?.id ?? now.replaces?.id ?? now.known;
    const isOnlyHere = now.isUnsaved && !now.isKept;
    [now.kept, now.replaces, now.unnoted, now.isTaken] = [undefined, undefined, undefined, true];
    this.#save.failed();
    if (!isOnlyHere) this.reopen();
    else if (id === undefined) this.#ask("sync");
    else this.stopped({ is: "taken", id });
  }

  reopen(): void {
    // Until it is known what there is, nothing is typed into it.
    this.#now.state = "opening";
    this.#ask("open");
  }
}
