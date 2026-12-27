import type { JobDto } from "@fdash-app/contracts";
import { jobUndoKind, undoCommands, undoOutcome, undoStateOf } from "@fdash-app/web-core";
import { createElement, type ReactNode } from "react";
import type { JobDetailProps, ModuleHost, ModuleInstance } from "../web-module.ts";
import { UndoDialog } from "./undo-dialog.tsx";
import type { ShownUndo, UndoDialogActions } from "./undo-dialog-state.ts";
import { outcomeText, refusalText } from "./undo-texts.ts";

/**
 * Undo in the shell (ADR-0055): the command asks the core what would go back (`CoreClient.undoJob`), the dialog shows
 * it, and only its button starts the undo, as a job of its own (`submitJob`). A job's row says what became of it. The
 * glyph and the buttons are web-core's job action (`UNDO_MODULE.jobActions`), drawn by the shell.
 */
export class UndoRuntime implements ModuleInstance, UndoDialogActions {
  readonly #host: ModuleHost;
  readonly #listeners = new Set<() => void>();
  readonly commands: ReturnType<typeof undoCommands>;
  #shown: ShownUndo | null = null;

  constructor(host: ModuleHost) {
    this.#host = host;
    this.commands = undoCommands({ jobs: host.jobs, preview: (job, passed) => void this.#look(job, passed) });
  }

  readonly subscribe = (listener: () => void): (() => void) => {
    this.#listeners.add(listener);
    return () => void this.#listeners.delete(listener);
  };

  readonly overlay = (): ReactNode =>
    this.#shown === null
      ? null
      : createElement(UndoDialog, {
          key: this.#shown.job.id,
          t: this.#host.t,
          shown: this.#shown,
          jobs: this.#host.jobs(),
          actions: this,
        });

  readonly jobDetail = ({ job }: JobDetailProps): string | null => {
    const { t } = this.#host;
    const jobs = this.#host.jobs();
    const outcome = undoOutcome(job, jobs);
    const did = outcome === undefined ? [] : [outcomeText(t, outcome, jobUndoKind(job, jobs) ?? "undo")];
    const state = undoStateOf(job, jobs);
    if (state !== undefined) return [...did, t(`undo.state.${state}`)].join(" · ");
    if (did.length > 0) return did.join(" · ");
    return job.undoable === false ? t("undo.state.tooOld") : null;
  };

  /** Closes the dialog; a plan nobody started is given up. */
  close(): void {
    const step = this.#shown?.step;
    this.#show(null);
    if (step?.kind !== "preview" || step.sending || step.preview.plan === undefined) return;
    void this.#host.client.discardPlan({ params: { id: step.preview.plan.id } });
  }

  confirm(excluded: readonly number[]): void {
    void this.#submit(excluded);
  }

  async #look(job: JobDto, passed?: JobDto): Promise<void> {
    if (this.#shown !== null) return;
    const { client, t } = this.#host;
    const looking: ShownUndo = { job, passed, step: { kind: "looking" } };
    this.#show(looking);
    const result = await client.undoJob({ params: { id: job.id } });
    if (this.#shown !== looking) {
      // Closed meanwhile.
      const plan = result.ok ? result.value.plan : undefined;
      if (plan !== undefined) void client.discardPlan({ params: { id: plan.id } });
      return;
    }
    this.#show({
      job,
      passed,
      step: result.ok
        ? { kind: "preview", preview: result.value, sending: false, refusal: null }
        : { kind: "refused", reason: refusalText(t, result.error) },
    });
  }

  async #submit(excluded: readonly number[]): Promise<void> {
    const { client, t, notify, reloadJobs } = this.#host;
    const shown = this.#shown;
    if (shown?.step.kind !== "preview" || shown.step.sending) return;
    const { step } = shown;
    const { plan } = step.preview;
    if (plan === undefined) return;
    const sending: ShownUndo = { ...shown, step: { ...step, sending: true, refusal: null } };
    this.#show(sending);
    const result = await client.submitJob({
      body: { planId: plan.id, ...(excluded.length === 0 ? {} : { excludedOperations: [...excluded] }) },
    });
    const isOpen = this.#shown === sending;
    if (!result.ok && result.error.kind === "api") {
      const refusal = refusalText(t, result.error);
      if (isOpen) this.#show({ ...shown, step: { ...step, refusal } });
      else notify(refusal, "error");
      return;
    }
    if (isOpen) this.#show(null);
    // Without an answer the core may have the job all the same, so the dialog does not offer to start it again.
    if (!result.ok) notify(t("undo.unknown", { reason: refusalText(t, result.error) }), "error");
    reloadJobs();
  }

  #show(shown: ShownUndo | null): void {
    this.#shown = shown;
    for (const listener of this.#listeners) listener();
  }
}
