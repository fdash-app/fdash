/** Gives the steps of a text to the core, and has it write them into the file. */
import type { CallOptions } from "../ports/core-client.ts";
import { answered, type Refusal } from "./core-answers.ts";
import type { CoreNews, TextParts } from "./core-news.ts";
import type { ChangedTextDeps } from "./ports.ts";
import type { SaveWanted } from "./save-wanted.ts";
import type { TextInHand } from "./text-in-hand.ts";
import type { TextStanding } from "./text-standing.ts";

type Sent = Refusal | undefined;

export class TextSender {
  readonly #deps: ChangedTextDeps;
  readonly #hand: TextInHand;
  readonly #now: TextStanding;
  readonly #save: SaveWanted;
  readonly #news: CoreNews;

  constructor(deps: ChangedTextDeps, { hand, standing, save }: TextParts, news: CoreNews) {
    [this.#deps, this.#hand, this.#now, this.#save, this.#news] = [deps, hand, standing, save, news];
  }

  /** Sends what the core has not, or as much as one request takes. */
  async send(options?: CallOptions): Promise<Sent> {
    const { client, path, plugin, view } = this.#deps;
    const { kept, replaces: before } = this.#now;
    const replaces = before === undefined ? {} : { replaces: { id: before.id, claim: before.claim } };
    const steps = [...this.#hand.batch()];
    if (kept !== undefined) {
      const body = { claim: kept.claim, steps };
      const added = await answered(client.addChangedSteps({ params: { id: kept.id }, body }, options));
      if ("refusal" in added) return added.refusal;
      this.#hand.taken(added.value.lastStep);
      return undefined;
    }
    const body = { path, plugin, view, ...this.#hand.original, steps };
    const begun = await answered(client.keepChangedFile({ body: { ...body, ...replaces } }, options));
    if ("refusal" in begun) return begun.refusal;
    const { id, claim, lastStep } = begun.value;
    this.#now.kept = { id, claim: claim.id };
    this.#now.replaces = undefined;
    this.#now.known = id;
    this.#hand.taken(lastStep);
    return undefined;
  }

  async startSave({ directly, upTo }: { readonly directly: boolean; readonly upTo: number }): Promise<Sent> {
    const { client, plugin, preview } = this.#deps;
    const { kept } = this.#now;
    if (kept === undefined) return undefined;
    const sha256 = this.#hand.digestAfter(upTo);
    if (sha256 === "") return { is: "textDiffers", why: `Step ${upTo} is not known here any more` };
    const body = { claim: kept.claim, lastStep: upTo, sha256, plugin, directly };
    const saved = await answered(client.saveChangedFile({ params: { id: kept.id }, body }));
    if ("refusal" in saved) return saved.refusal;
    const { value } = saved;
    if (value.type === "saved") {
      this.#news.fileHas(upTo);
      this.#news.saved(upTo);
      // Nothing is kept of a text that is saved whole.
      if (this.#hand.sent <= upTo) this.#now.kept = undefined;
      return undefined;
    }
    if (value.type === "job") {
      this.#save.running = { id: value.job.id, upTo, isJob: true };
      return undefined;
    }
    const { plan } = value;
    const before = this.#save.plan;
    this.#save.plan = plan.id;
    this.#save.running = { id: plan.id, upTo, isJob: false };
    if (!preview(plan, before)) this.#news.notSaved({ reason: "cancelled" });
    return undefined;
  }
}
