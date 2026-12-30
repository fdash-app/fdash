/**
 * The changed files of the core in memory (ADR-0061), with the faults of a line and of a disk: what a request did is there also when its
 * answer never came. Saves wait for `runSaves`.
 */
import {
  CHANGED_STEP_EXTRA_BYTES,
  CHANGED_STEPS_MAX_BYTES,
  type ChangedFileDto,
  type ChangedFileEventDto,
  type ChangedStepDto,
  formatPathText,
  type JobDto,
  type PlanDto,
  type TextEncodingDto,
  type VfsPathDto,
} from "@fdash-app/contracts";
import type { ChangedTextDeps, FileOnDisk, TextFiles } from "../changed-texts/index.ts";
import type { ClientResult, CoreClientError } from "../ports/core-client.ts";
import { fakeDigest, fromUtf8, utf8, withStep } from "./fake-edit-logic.ts";

interface Kept {
  file: ChangedFileDto;
  original: Uint8Array;
  steps: ChangedStepDto[];
  /** The last step of a save that was tried: the file may have the text up to there though nobody noted it. */
  tried: number | undefined;
}

type NotSaved = NonNullable<ChangedFileEventDto["notSaved"]>["reason"];
/** How a save is: its plan waits for the user, its job runs, or it is over for a reason that nobody noted yet. */
type SaveState = "planned" | "running" | NotSaved;

type Client = ChangedTextDeps["client"];

const AWAY: CoreClientError = { kind: "network", message: "not reached" };
const refused = (code: "CONFLICT" | "VALIDATION_ERROR" | "NOT_FOUND", details: Record<string, unknown>) =>
  ({ kind: "api", code, message: `refused: ${String(details.reason)}`, details }) as CoreClientError;
const conflict = (reason: string, more: Record<string, unknown> = {}) =>
  refused("CONFLICT", { reason, ...more });

class Refused extends Error {
  readonly error: CoreClientError;
  constructor(error: CoreClientError) {
    super(error.message);
    this.error = error;
  }
}

export class FakeChangedFiles {
  readonly disk = new Map<string, Uint8Array>();
  readonly kept = new Map<string, Kept>();
  /** Every request by the name of its route. */
  readonly asked: string[] = [];
  /** Why requests were refused, by the reason of a conflict or a limit. */
  readonly refused: string[] = [];
  /** The ids that some client shows. */
  inUse: readonly string[] = [];
  isAway = false;
  /** Nothing can be written where the files are. */
  isReadOnly = false;
  /** The next so many answers get lost, after the core did what it was asked. */
  lostAnswers = 0;
  /** A save asks the user first. */
  hasPreview = false;
  readonly #saves = new Map<string, SaveState>();
  maxText = 512 * 1024;
  maxSteps = CHANGED_STEPS_MAX_BYTES;
  /** Runs while a request is under way, after the core did it and before the answer comes. */
  beforeAnswer: ((route: string) => void) | undefined;
  readonly #listeners = new Set<(event: ChangedFileEventDto) => void>();
  #ids = 0;
  #now = 1_000;

  readonly subscribe = (listener: (event: ChangedFileEventDto) => void): (() => void) => {
    this.#listeners.add(listener);
    return () => this.#listeners.delete(listener);
  };

  write(path: VfsPathDto, text: string): void {
    this.disk.set(formatPathText(path), utf8(text));
  }

  read(path: VfsPathDto): string | undefined {
    const bytes = this.disk.get(formatPathText(path));
    return bytes === undefined ? undefined : fromUtf8(bytes);
  }

  /** The text that the core could show after everything else was lost. */
  textOf(path: VfsPathDto): string | undefined {
    const kept = this.#at(path);
    if (kept === undefined) return undefined;
    return fromUtf8(kept.steps.reduce(withStep, kept.original));
  }

  readonly client: Client = {
    listChangedFiles: () =>
      this.#answer("list", () => {
        for (const kept of [...this.kept.values()]) this.#settled(kept);
        return { items: [...this.kept.values()].map(({ file }) => file), inUse: [...this.inUse] };
      }),
    getChangedFile: ({ params: { id } }) =>
      this.#answer("get", () => {
        this.#settled(this.#of(id));
        const { file, steps } = this.#of(id);
        return { file, steps };
      }),
    keepChangedFile: ({ body }) =>
      this.#answer("keep", () => {
        const { plugin, view, original, encoding, steps, replaces } = body;
        const path = body.path as VfsPathDto;
        const [first] = steps;
        const base = (first?.number ?? 1) - 1;
        const known = this.#at(path);
        if (known !== undefined && known.file.id !== replaces?.id) {
          const { file } = known;
          const isSame =
            file.original.sha256 === original && file.original.step === base && file.encoding === encoding;
          if (file.claim.view !== view || !isSame)
            throw new Refused(conflict("alreadyChanged", { id: file.id }));
          return this.#more(known, steps);
        }
        if (replaces !== undefined && known !== undefined) {
          if (known.file.claim.id !== replaces.claim) throw new Refused(conflict("claimed"));
          if (this.#settled(known)) this.#endPlan(known);
        }
        // All of it may just have been noted as saved.
        const replaced = known === undefined ? undefined : this.kept.get(known.file.id);
        let from = this.disk.get(formatPathText(path));
        if (replaced?.file.original.sha256 === original) from = replaced.original;
        if (from === undefined) throw new Refused(refused("NOT_FOUND", {}));
        if (fakeDigest(from) !== original) throw new Refused(conflict("changed", { sha256: "" }));
        const now = this.#tick();
        const file: ChangedFileDto = {
          id: this.#id("c"),
          path,
          plugin,
          ...(encoding === undefined ? {} : { encoding }),
          original: { sha256: original, size: from.length, step: base },
          lastStep: base,
          size: from.length,
          startedAt: now,
          changedAt: now,
          claim: { id: this.#id("k"), view },
        };
        const kept: Kept = { file, original: from, steps: [], tried: undefined };
        const added = this.#add(kept, steps);
        if (replaced !== undefined) this.end(replaced.file.id, "replaced");
        this.kept.set(added.id, kept);
        this.#publish({ file: added });
        return added;
      }),
    claimChangedFile: ({ params: { id }, body: { view } }) =>
      this.#answer("claim", () => {
        this.#settled(this.#of(id));
        const kept = this.#of(id);
        kept.file = { ...kept.file, claim: { id: this.#id("k"), view } };
        this.#publish({ file: kept.file });
        return kept.file;
      }),
    addChangedSteps: ({ params: { id }, body: { claim, steps } }) =>
      this.#answer("steps", () => ({ lastStep: this.#more(this.#of(id, claim), steps).lastStep })),
    saveChangedFile: ({ params: { id }, body: { claim, lastStep, directly, sha256 } }) =>
      this.#answer("save", () => {
        const kept = this.#of(id, claim);
        const { file } = kept;
        if (lastStep > file.lastStep) throw new Refused(conflict("stepMissing", { lastStep: file.lastStep }));
        const isKnown = lastStep >= file.original.step;
        if (isKnown && sha256 !== undefined && sha256 !== fakeDigest(this.#after(kept, lastStep)))
          throw new Refused(conflict("textDiffers"));
        if (!this.#settled(kept)) return { type: "saved" as const };
        const { saving } = kept.file;
        if (saving?.upTo === lastStep) return this.#saveOf(saving.id);
        this.#endPlan(kept);
        if (lastStep < kept.file.original.step || this.#isNoted(kept, lastStep))
          return { type: "saved" as const };
        const job = this.#id("j");
        kept.file = { ...kept.file, saving: { id: job, upTo: lastStep } };
        kept.tried = lastStep;
        this.#publish({ file: kept.file });
        this.#saves.set(job, !directly || this.hasPreview ? "planned" : "running");
        return this.#saveOf(job);
      }),
    discardChangedFile: ({ params: { id }, query }) =>
      this.#answer("discard", () => {
        const kept = this.#of(id, query?.claim);
        if (query?.lastStep !== undefined && query.lastStep !== String(kept.file.lastStep))
          throw new Refused(conflict("claimed"));
        if (this.#settled(kept)) {
          this.#endPlan(kept);
          this.end(id, "discarded");
        }
        return undefined as never;
      }),
  };

  readonly files: TextFiles = {
    isReadOnly: async () => {
      await Promise.resolve();
      return this.isAway ? undefined : this.isReadOnly;
    },
    read: async (path, most): Promise<FileOnDisk> => {
      await Promise.resolve();
      this.asked.push("read");
      if (this.isAway) return { is: "away" };
      const bytes = this.disk.get(formatPathText(path));
      this.beforeAnswer?.("read");
      if (bytes === undefined) return { is: "gone" };
      return bytes.length > most ? { is: "tooLarge" } : { is: "there", bytes };
    },
    original: async (id) => {
      await Promise.resolve();
      if (this.isAway) return undefined;
      const kept = this.kept.get(id);
      return kept === undefined ? "gone" : { bytes: kept.original, sha256: kept.file.original.sha256 };
    },
    lettersOf: () => this.#letters("utf-8"),
    lettersIn: (_, encoding) => this.#letters(encoding),
  };

  /** The user confirms the plans, and the jobs of the saves run to their ends. */
  runSaves(reason?: NotSaved): void {
    for (const kept of [...this.kept.values()]) {
      const { saving, original, path } = kept.file;
      const state = this.#saves.get(saving?.id ?? "");
      if (saving !== undefined && (state === "planned" || state === "running")) {
        const bytes = this.disk.get(formatPathText(path));
        const isForeign = bytes !== undefined && fakeDigest(bytes) !== original.sha256;
        this.#saves.set(saving.id, reason ?? (isForeign ? "changed" : "failed"));
        if (reason === undefined && !isForeign)
          this.disk.set(formatPathText(path), this.#after(kept, saving.upTo));
      }
      this.#settled(kept);
    }
  }

  /** The plans expire, which is noted when somebody looks at the changes. */
  expirePlans(): void {
    for (const [id, state] of this.#saves) if (state === "planned") this.#saves.set(id, "cancelled");
  }

  /** The core was killed and started again: what it kept is there, but no save goes on. */
  restart(): void {
    this.expirePlans();
    for (const [id, state] of this.#saves) if (state === "running") this.#saves.set(id, "interrupted");
  }

  end(id: string, ended: NonNullable<ChangedFileEventDto["ended"]>): void {
    const kept = this.kept.get(id);
    if (kept === undefined) return;
    this.kept.delete(id);
    this.#publish({ file: kept.file, ended });
  }

  async #answer<T>(route: string, act: () => T): Promise<ClientResult<T>> {
    await Promise.resolve();
    this.asked.push(route);
    if (this.isAway) return { ok: false, error: AWAY };
    let answer: ClientResult<T>;
    try {
      answer = { ok: true, value: act() };
    } catch (error) {
      if (!(error instanceof Refused)) throw error;
      answer = { ok: false, error: error.error };
    }
    if (!answer.ok && answer.error.kind === "api") this.refused.push(String(answer.error.details?.reason));
    this.beforeAnswer?.(route);
    await Promise.resolve();
    if (this.lostAnswers === 0) return answer;
    this.lostAnswers -= 1;
    return { ok: false, error: AWAY };
  }

  async #letters(encoding: TextEncodingDto) {
    await Promise.resolve();
    return this.isAway ? undefined : { encoding };
  }

  #of(id: string, claim?: string): Kept {
    const kept = this.kept.get(id);
    if (kept === undefined) throw new Refused(refused("NOT_FOUND", { changedFile: id }));
    if (claim !== undefined && kept.file.claim.id !== claim) throw new Refused(conflict("claimed"));
    return kept;
  }

  #at(path: VfsPathDto): Kept | undefined {
    const name = formatPathText(path);
    return [...this.kept.values()].find(({ file }) => formatPathText(file.path) === name);
  }

  #saveOf(id: string) {
    return this.#saves.get(id) === "planned"
      ? { type: "plan" as const, plan: { id } as PlanDto }
      : { type: "job" as const, job: { id } as JobDto };
  }

  /** Notes the end of a save that is over. Answers whether something is still kept. */
  #settled(kept: Kept): boolean {
    const { saving, ...file } = kept.file;
    const state = this.#saves.get(saving?.id ?? "");
    if (saving === undefined || state === undefined || state === "planned" || state === "running")
      return true;
    this.#saves.delete(saving.id);
    // The file decides, never what is said of the job.
    const bytes = this.disk.get(formatPathText(file.path));
    if (bytes !== undefined && fakeDigest(bytes) === fakeDigest(this.#after(kept, saving.upTo)))
      return this.#saved(kept, saving.upTo);
    kept.file = file;
    this.#publish({ file, notSaved: { ...saving, reason: state } });
    return true;
  }

  /** Whether the file has the text up to this step already, which is noted; so is that of a save that was tried before. */
  #isNoted(kept: Kept, upTo: number): boolean {
    const bytes = this.disk.get(formatPathText(kept.file.path));
    if (bytes === undefined) return false;
    const digest = fakeDigest(bytes);
    for (const step of [upTo, kept.tried]) {
      if (step === undefined || step > kept.file.lastStep) continue;
      if (digest !== fakeDigest(this.#after(kept, step))) continue;
      return !this.#saved(kept, step) || step >= upTo || this.#isNoted(kept, upTo);
    }
    if (digest !== kept.file.original.sha256) throw new Refused(conflict("changed", { sha256: digest }));
    return false;
  }

  /** A save that nobody confirmed gives way, one that runs does not. */
  #endPlan(kept: Kept): void {
    const { saving, ...file } = kept.file;
    if (saving === undefined) return;
    if (this.#saves.get(saving.id) === "running") throw new Refused(conflict("saving"));
    this.#saves.delete(saving.id);
    kept.file = file;
  }

  #more(kept: Kept, steps: readonly ChangedStepDto[]): ChangedFileDto {
    const { lastStep } = kept.file;
    const file = this.#add(kept, steps);
    if (file.lastStep !== lastStep) this.#publish({ file });
    return file;
  }

  #add(kept: Kept, steps: readonly ChangedStepDto[]): ChangedFileDto {
    const all = [...kept.steps];
    let last = kept.file.lastStep;
    for (const step of steps) {
      if (step.number <= last) {
        const known = all.find(({ number }) => number === step.number);
        if (known !== undefined && JSON.stringify(known) !== JSON.stringify(step))
          throw new Refused(conflict("stepDiffers"));
        continue;
      }
      if (step.number !== last + 1) throw new Refused(conflict("stepMissing", { lastStep: last }));
      all.push(step);
      last = step.number;
    }
    const text = all.reduce(withStep, kept.original);
    if (text.length > this.maxText) throw new Refused(refused("VALIDATION_ERROR", { reason: "tooLarge" }));
    if (
      all.reduce((sum, { came }) => sum + (came.length * 3) / 4 + CHANGED_STEP_EXTRA_BYTES, 0) > this.maxSteps
    )
      throw new Refused(refused("VALIDATION_ERROR", { reason: "tooManySteps" }));
    kept.steps = all;
    kept.file = { ...kept.file, lastStep: last, size: text.length, changedAt: this.#tick() };
    return kept.file;
  }

  #after(kept: Kept, upTo: number): Uint8Array {
    return kept.steps.filter(({ number }) => number <= upTo).reduce(withStep, kept.original);
  }

  /** Answers whether something is still kept. */
  #saved(kept: Kept, upTo: number): boolean {
    const original = this.#after(kept, upTo);
    kept.original = original;
    kept.steps = kept.steps.filter(({ number }) => number > upTo);
    const { size, length } = { size: original.length, length: kept.steps.length };
    kept.tried = undefined;
    const { saving: _, ...file } = kept.file;
    kept.file = { ...file, original: { sha256: fakeDigest(original), size, step: upTo } };
    if (length === 0) this.kept.delete(kept.file.id);
    this.#publish({
      file: kept.file,
      savedUpTo: upTo,
      ...(length === 0 ? { ended: "saved" as const } : {}),
    });
    return length > 0;
  }

  #publish(event: ChangedFileEventDto): void {
    for (const listener of this.#listeners) if (!this.isAway) listener(event);
  }

  #id(kind: string): string {
    this.#ids += 1;
    return `${kind}${this.#ids}`;
  }

  #tick(): number {
    this.#now += 1;
    return this.#now;
  }
}
