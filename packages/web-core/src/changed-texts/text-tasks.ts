/** What is asked of the core for one text, one after the other. */
import { CHANGED_TEXT_MAX_BYTES } from "@fdash-app/contracts";
import { answered, type Refusal } from "./core-answers.ts";
import type { CoreNews, Task, TextParts } from "./core-news.ts";
import { discardOwn, discardSeen, discardUnheard } from "./discard.ts";
import { type KeptText, TextOpener } from "./open-text.ts";
import { type ChangedTextDeps, hasName, type TextSelection } from "./ports.ts";
import type { SaveWanted } from "./save-wanted.ts";
import type { TextInHand } from "./text-in-hand.ts";
import type { Stop, TextStanding } from "./text-standing.ts";

/** `later`: it is to be tried again soon. */
export type Outcome = Refusal | { readonly is: "later" } | undefined;

/** The page that had this view before may not be gone yet: it is waited for so often. */
const MOST_LEAVING = 6;

export interface TaskHooks {
  readonly ask: (task: Task) => void;
  /** Another text by itself, once no letters are being composed; `change` answers where the cursor goes. */
  readonly byItself: (change: () => TextSelection | undefined) => Promise<void>;
  readonly selection: () => TextSelection;
}

export class TextTasks {
  readonly #deps: ChangedTextDeps;
  readonly #hand: TextInHand;
  readonly #now: TextStanding;
  readonly #save: SaveWanted;
  readonly #news: CoreNews;
  readonly #hooks: TaskHooks;
  readonly #opener: TextOpener;
  #leaving = 0;

  constructor(deps: ChangedTextDeps, text: TextParts, news: CoreNews, hooks: TaskHooks) {
    this.#news = news;
    [this.#deps, this.#hand, this.#now, this.#save] = [deps, text.hand, text.standing, text.save];
    this.#hooks = hooks;
    this.#opener = new TextOpener(deps);
  }

  do(task: Task): Promise<Outcome> {
    switch (task) {
      case "claim":
        return this.#claim();
      case "discard":
      case "load":
        return this.#drop();
      case "own":
        return this.#own();
      case "clear":
        return this.clear();
      case "open":
        return this.#open();
      case "sync":
        return this.#sync();
      case "look":
        return this.#look();
    }
  }

  /**
   * Another text, or none, in the place of the one that is shown: the only way there. While the text can be typed in, what is unsaved in
   * it at this very moment is never replaced, whatever was so when somebody began to look; `instead` then becomes a question for the
   * user. Whoever replaces it with the user's consent has first made that nothing can be typed. `change` answers whether there is
   * another text to show.
   */
  #replace(instead: Stop | "gone", change: () => boolean): Promise<void> {
    return this.#hooks.byItself(() => {
      const now = this.#now;
      // The user gave it up meanwhile, and that comes next. Or its logic broke, and what was typed is nowhere else.
      if (now.isDropping || now.isBroken) return undefined;
      if (now.state === "editing" && now.isUnsaved) {
        now.watched = undefined;
        if (instead === "gone") now.isGone = true;
        else this.#news.stopped(instead);
        return undefined;
      }
      // A save that they wanted was one of the text before, not of the next one.
      this.#save.failed();
      // At first where the file was left, later where the cursor was.
      const isFirst = this.#hand.edited === undefined;
      if (!change()) return undefined;
      const { text } = this.#hand;
      const at = isFirst ? this.#deps.logic.unitAt(this.#deps.byte) : this.#hooks.selection().to;
      const to = Math.min(at, text.length);
      return { from: to, to };
    });
  }

  /** The view goes on with what is kept. */
  async #claim(): Promise<Outcome> {
    const now = this.#now;
    const id = now.watched?.file.id;
    if (id === undefined) return undefined;
    const claimed = await this.#claimOf(id);
    if ("refusal" in claimed) return this.#openInstead(claimed.refusal);
    const text = await this.#opener.load(id);
    if ("refusal" in text) return this.#openInstead(text.refusal);
    await this.#replace({ is: "taken", id }, () => {
      this.#openKept(text);
      now.state = "editing";
      [now.watched, now.isTaken, now.stop, now.notSaved] = [undefined, false, undefined, undefined];
      now.kept = { id, claim: claimed.value.claim.id };
      const { saving } = text.file;
      if (saving !== undefined) this.#save.running = { ...saving, isJob: false };
      this.#typeRescued();
      return true;
    });
    this.#hooks.ask("look");
    return undefined;
  }

  #claimOf(id: string) {
    const { client, view } = this.#deps;
    return answered(client.claimChangedFile({ params: { id }, body: { view } }));
  }

  #openInstead(refusal: Refusal): Outcome {
    if (refusal.is !== "missing") return refusal;
    this.#news.reopen();
    return undefined;
  }

  /** The user wants it: the text goes, and that of the file or of the other view comes. */
  async #drop(): Promise<Outcome> {
    const now = this.#now;
    const isOwn = now.kept !== undefined || now.replaces !== undefined;
    const refusal = await (isOwn || now.givenUp === undefined
      ? this.clear()
      : discardSeen(this.#deps.client, now.givenUp));
    if (refusal !== undefined) return refusal;
    [now.stop, now.watched, now.trouble, now.notSaved] = [undefined, undefined, undefined, undefined];
    now.isDropping = false;
    this.#save.failed();
    this.#news.reopen();
    return undefined;
  }

  /** The core keeps nothing of this view any more. */
  readonly clear = (): Promise<Outcome> => discardOwn(this.#deps.client, this.#now);

  /** The user gives up a text whose logic broke or that was never opened. */
  async letGo(): Promise<Outcome> {
    const isHeard = (this.#now.kept ?? this.#now.replaces) !== undefined;
    const refusal = await (isHeard ? this.clear() : discardUnheard(this.#deps, this.#opener, this.#now));
    if (refusal !== undefined) return refusal;
    this.#now.rescued = undefined;
    this.#hand.forget();
    return undefined;
  }

  /** The user's text stays, as a change of what somebody else left. */
  async #own(): Promise<Outcome> {
    const now = this.#now;
    const { stop } = now;
    if (stop === undefined || (stop.is === "changed" && stop.bytes === undefined)) return undefined;
    if (stop.is === "taken") {
      const claimed = await this.#claimOf(stop.id);
      if ("refusal" in claimed && claimed.refusal.is !== "missing") return claimed.refusal;
      now.replaces =
        "refusal" in claimed ? undefined : { id: stop.id, claim: claimed.value.claim.id, isOther: true };
      this.#news.oneStep();
    } else if (stop.is === "discarded") this.#news.oneStep();
    else if (stop.bytes !== undefined) {
      [now.replaces, now.kept] = [now.kept ?? now.replaces, undefined];
      this.#hand.keepOver(stop.bytes);
      this.#save.renumber(this.#hand.last);
    }
    [now.stop, now.isTaken, now.notSaved, now.unnoted] = [undefined, false, undefined, undefined];
    return undefined;
  }

  async #open(): Promise<Outcome> {
    const now = this.#now;
    const found = await this.#opener.find(now.known);
    if ("refusal" in found) return found.refusal;
    const { file, isInUse } = found;
    if (file === undefined) {
      const fresh = await this.#opener.fresh();
      if (fresh === "tooLarge" || !("refusal" in fresh)) await this.#fresh(fresh);
      else if (fresh.refusal.is === "missing") await this.#fail("gone", () => (now.isGone = true));
      else return fresh.refusal;
      return undefined;
    }
    const { id } = file;
    if (file.encoding === undefined) {
      // Not this view's to go on with, nor to discard.
      await this.#fail({ is: "taken", id }, () => (now.isOfBytes = true));
      return undefined;
    }
    if (this.#isOwn(file.claim.view) && !now.isTaken) {
      if (!isInUse) {
        now.watched = { file, isElsewhere: false };
        this.#hooks.ask("claim");
        return undefined;
      }
      this.#leaving += 1;
      if (this.#leaving <= MOST_LEAVING) return { is: "later" };
    }
    const text = await this.#opener.load(id);
    if ("refusal" in text) return text.refusal.is === "missing" ? { is: "later" } : text.refusal;
    await this.#replace({ is: "taken", id }, () => {
      this.#openKept(text);
      now.state = "watching";
      now.watched = { file: text.file, isElsewhere: isInUse || now.isTaken };
      if (now.rescued === undefined) return true;
      // Typed before this view was there: it is asked about as if the other one had come just now.
      this.#hand.open(text.original, text.file.original.step);
      [now.state, now.watched] = ["editing", undefined];
      this.#typeRescued();
      if (now.isUnsaved) this.#news.stopped({ is: "taken", id });
      else this.#news.reopen();
      return true;
    });
    const isUndone = this.#hand.edited?.isChanged === false && text.file.saving === undefined;
    if (now.state !== "watching" || isInUse || !isUndone) return undefined;
    // Everything was undone at another time: there is nothing to ask about, unless a view goes on with it just now.
    const refusal = await discardSeen(this.#deps.client, text.file);
    if (refusal === undefined) this.#news.reopen();
    return refusal?.is === "claimed" ? { is: "later" } : refusal;
  }

  /** Whether the changes are of this view, or of one before it that was the same for the user. */
  #isOwn(view: string): boolean {
    if (view === this.#deps.view) return true;
    // Any later one with the name is that of another window, which was opened with the same tabs.
    return this.#hand.edited === undefined && hasName(view, this.#deps.name);
  }

  #openKept({ file, steps, original }: KeptText): void {
    this.#now.known = file.id;
    this.#hand.open(original, file.original.step, steps);
  }

  #fail(instead: Stop | "gone", why: () => void): Promise<void> {
    const now = this.#now;
    return this.#replace(instead, () => {
      [now.state, now.watched, now.trouble] = ["failed", undefined, { why: undefined }];
      [now.isGone, now.isOfBytes] = [false, false];
      why();
      return false;
    });
  }

  async #fresh(file: Exclude<Awaited<ReturnType<TextOpener["withLetters"]>>, { refusal: unknown }>) {
    const now = this.#now;
    if (file === "tooLarge") {
      return this.#replace({ is: "changed", bytes: undefined }, () => {
        now.state = "tooLarge";
        return false;
      });
    }
    return this.#replace({ is: "changed", bytes: file.bytes }, () => {
      this.#hand.open(file);
      now.state = "editing";
      [now.watched, now.stop, now.isTaken, now.isGone] = [undefined, undefined, false, false];
      now.known = undefined;
      const isOther = now.rescued !== undefined && now.rescued.saved !== this.#hand.edited?.saved;
      this.#typeRescued();
      if (isOther && now.isUnsaved) this.#news.stopped({ is: "changed", bytes: file.bytes });
      return true;
    });
  }

  /** The text that the view before could not keep takes the place of the one that was opened, as if it was typed. */
  #typeRescued(): void {
    const { rescued } = this.#now;
    this.#now.rescued = undefined;
    if (rescued !== undefined && rescued.text !== this.#hand.text)
      this.#hand.typed(rescued.text, rescued.text.length, undefined);
  }

  /** Events may have been missed: how is what is kept now? */
  async #sync(): Promise<Outcome> {
    const now = this.#now;
    if (now.state !== "editing") {
      if (now.state === "watching" || now.state === "opening") this.#hooks.ask("open");
      return undefined;
    }
    const found = await this.#opener.find(now.kept?.id ?? now.known);
    if ("refusal" in found) return found.refusal;
    const { file } = found;
    this.#hooks.ask("look");
    if (now.kept === undefined) {
      if (file === undefined || now.stop !== undefined) return undefined;
      if (file.claim.view === this.#deps.view) {
        // The answer to the first steps never came, or that to a claim of what another view typed.
        now.replaces = { id: file.id, claim: file.claim.id, isOther: true };
        this.#news.sendAgain();
      } else {
        now.known = file.id;
        this.#news.lost();
      }
      return undefined;
    }
    if (file?.id !== now.kept.id) {
      // Saved, or dropped by somebody: the file on the disk tells.
      now.kept = undefined;
      return undefined;
    }
    if (file.claim.id !== now.kept.claim) {
      this.#news.lost();
      return undefined;
    }
    // One step that took the place of all begins from the same file with another number.
    if (file.original.sha256 !== this.#hand.edited?.saved) this.#news.fileHas(file.original.step);
    const { running } = this.#save;
    if (running !== undefined && file.saving?.id !== running.id) this.#endOf(running.upTo);
    return undefined;
  }

  /** Compares the file on the disk with what is known of it. */
  async #look(): Promise<Outcome> {
    const now = this.#now;
    if (now.state !== "editing") return undefined;
    const disk = await this.#deps.files.read(this.#deps.path, CHANGED_TEXT_MAX_BYTES);
    if (disk.is === "away") return { is: "away" };
    const running = this.#save.running?.upTo;
    now.isGone = disk.is === "gone";
    if (disk.is === "there") {
      const number = this.#hand.whichHas(disk.bytes);
      if (number !== undefined) this.#found(number);
      else if (now.isUnsaved) this.#news.stopped({ is: "changed", bytes: disk.bytes });
      else {
        const refusal = await this.clear();
        if (refusal !== undefined) return refusal;
        const file = await this.#opener.withLetters(disk.bytes);
        if (file !== "tooLarge" && "refusal" in file) return file.refusal;
        await this.#fresh(file);
      }
    } else if (disk.is !== "gone") this.#news.stopped({ is: "changed", bytes: undefined });
    // Nothing is kept any more, so no event will say how a save ended.
    if (now.kept === undefined && running !== undefined) this.#endOf(running);
    return undefined;
  }

  /** The file has the text as it was after a step, whoever wrote it. */
  #found(number: number): void {
    const now = this.#now;
    if (now.stop?.is === "changed") now.stop = undefined;
    if (number > this.#hand.saved) {
      this.#news.fileHas(number);
      this.#news.saved(number);
      if (now.kept !== undefined) now.unnoted = number;
    }
    // It was saved after all, as when fdash was stopped just then.
    if (!now.isUnsaved) now.notSaved = undefined;
  }

  /** A save up to this step runs no more. */
  #endOf(running: number): void {
    if (this.#hand.saved >= running) this.#news.saved(running);
    else this.#news.notSaved({ reason: "interrupted" });
  }
}
