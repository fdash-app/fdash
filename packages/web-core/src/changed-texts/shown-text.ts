/** Puts another text, or none, in the place of the one that is shown. Everything that does so by itself is here. */
import type { CoreNews, TextParts } from "./core-news.ts";
import type { KeptText, TextOpener } from "./open-text.ts";
import type { ChangedTextDeps, TextSelection } from "./ports.ts";
import type { SaveWanted } from "./save-wanted.ts";
import type { TextInHand } from "./text-in-hand.ts";
import type { Stop, TextStanding } from "./text-standing.ts";

export interface ShownTextHooks {
  /** Another text by itself, once no letters are being composed; `change` answers where the cursor goes. */
  readonly byItself: (change: () => TextSelection | undefined) => Promise<void>;
  readonly selection: () => TextSelection;
}

export class ShownText {
  readonly #deps: ChangedTextDeps;
  readonly #hand: TextInHand;
  readonly #now: TextStanding;
  readonly #save: SaveWanted;
  readonly #news: CoreNews;
  readonly #hooks: ShownTextHooks;

  constructor(deps: ChangedTextDeps, text: TextParts, news: CoreNews, hooks: ShownTextHooks) {
    [this.#deps, this.#news, this.#hooks] = [deps, news, hooks];
    [this.#hand, this.#now, this.#save] = [text.hand, text.standing, text.save];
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

  /** This view goes on with what is kept, under a claim of its own. */
  goOn(text: KeptText, claim: string): Promise<void> {
    const now = this.#now;
    const { id, saving } = text.file;
    return this.#replace({ is: "taken", id }, () => {
      this.#openKept(text);
      now.state = "editing";
      [now.watched, now.isTaken, now.stop, now.notSaved] = [undefined, false, undefined, undefined];
      now.kept = { id, claim };
      if (saving !== undefined) this.#save.running = { ...saving, isJob: false };
      this.#typeRescued();
      return true;
    });
  }

  /** What another view or another time left, to read until the user says what is to become of it. */
  watch(text: KeptText, how: { readonly isElsewhere: boolean; readonly isReadOnly: boolean }): Promise<void> {
    const now = this.#now;
    const { id, original } = text.file;
    return this.#replace({ is: "taken", id }, () => {
      this.#openKept(text);
      now.state = "watching";
      now.watched = { file: text.file, ...how };
      if (now.rescued === undefined) return true;
      // Typed before this view was there: it is asked about as if the other one had come just now.
      this.#hand.open(text.original, original.step);
      [now.state, now.watched] = ["editing", undefined];
      this.#typeRescued();
      if (now.isUnsaved) this.#news.stopped({ is: "taken", id });
      else this.#news.reopen();
      return true;
    });
  }

  /** Nothing can be shown: the file is gone, or changes of it are kept that are not of a text. */
  fail(instead: Stop | "gone"): Promise<void> {
    const now = this.#now;
    return this.#replace(instead, () => {
      [now.state, now.watched, now.trouble] = ["failed", undefined, { why: undefined }];
      [now.isGone, now.isOfBytes] = [instead === "gone", instead !== "gone"];
      return false;
    });
  }

  /** The file as it is. One that is too large or cannot be changed is shown by who only reads it. */
  fresh(
    file: Exclude<Awaited<ReturnType<TextOpener["withLetters"]>>, { refusal: unknown }>,
    isReadOnly = false,
  ): Promise<void> {
    const now = this.#now;
    const bytes = file === "tooLarge" ? undefined : file.bytes;
    return this.#replace({ is: "changed", bytes }, () => {
      if (file === "tooLarge" || isReadOnly) {
        now.state = isReadOnly ? "readOnly" : "tooLarge";
        now.watched = undefined;
        return false;
      }
      this.#hand.open(file);
      now.state = "editing";
      [now.watched, now.stop, now.isTaken, now.isGone] = [undefined, undefined, false, false];
      now.known = undefined;
      const isOther = now.rescued !== undefined && now.rescued.saved !== this.#hand.edited?.saved;
      this.#typeRescued();
      if (isOther && now.isUnsaved) this.#news.stopped({ is: "changed", bytes });
      return true;
    });
  }

  #openKept({ file, steps, original }: KeptText): void {
    this.#now.known = file.id;
    this.#hand.open(original, file.original.step, steps);
  }

  /** The text that the view before could not keep takes the place of the one that was opened, as if it was typed. */
  #typeRescued(): void {
    const { rescued } = this.#now;
    this.#now.rescued = undefined;
    if (rescued !== undefined && rescued.text !== this.#hand.text)
      this.#hand.typed(rescued.text, rescued.text.length, undefined);
  }
}
