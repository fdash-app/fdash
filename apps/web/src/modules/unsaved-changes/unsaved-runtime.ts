import type { ChangedFileDto } from "@fdash-app/contracts";
import {
  type CoreSignal,
  listedChanges,
  unsavedChangesCommands,
  viewedName,
  withChangedFile,
} from "@fdash-app/web-core";
import { createElement, type ReactNode } from "react";
import type { ModuleHost, ModuleInstance } from "../web-module.ts";
import { UnsavedListDialog, type UnsavedListDialogActions } from "./unsaved-list-dialog.tsx";

/** What the dialog shows: the list, or the question about one file. */
interface Shown {
  readonly asked: ChangedFileDto | null;
}

/**
 * The files with unsaved changes in the shell (ADR-0061). The list is read when the module gets its first listener and
 * again after the connection lost events; the events keep it up to date. The command shows it, and nothing is discarded
 * without a question.
 */
export class UnsavedRuntime implements ModuleInstance, UnsavedListDialogActions {
  readonly #host: ModuleHost;
  readonly #listeners = new Set<() => void>();
  readonly commands: ReturnType<typeof unsavedChangesCommands>;
  #list: readonly ChangedFileDto[] = [];
  #inUse: ReadonlySet<string> = new Set();
  #shown: Shown | null = null;
  #stop: (() => void) | undefined;
  /** Counts the events: an answer that was asked before one of them is out of date. */
  #events = 0;

  constructor(host: ModuleHost) {
    this.#host = host;
    this.commands = unsavedChangesCommands({ count: () => this.#list.length, show: () => this.#open() });
  }

  readonly subscribe = (listener: () => void): (() => void) => {
    this.#listeners.add(listener);
    if (this.#stop === undefined) {
      this.#stop = this.#host.client.subscribe((signal) => this.#heard(signal));
      void this.#read();
    }
    return () => {
      this.#listeners.delete(listener);
      if (this.#listeners.size > 0) return;
      this.#stop?.();
      this.#stop = undefined;
    };
  };

  readonly overlay = (): ReactNode =>
    this.#shown === null
      ? null
      : createElement(UnsavedListDialog, {
          t: this.#host.t,
          files: listedChanges(this.#list),
          asked: this.#shown.asked,
          inUse: this.#inUse,
          actions: this,
        });

  close(): void {
    this.#show(null);
  }

  openFile(file: ChangedFileDto): void {
    this.#show(null);
    this.#host.editFile(file.path);
  }

  ask(file: ChangedFileDto | null): void {
    this.#show({ asked: file });
  }

  discard(file: ChangedFileDto): void {
    this.#show({ asked: null });
    void this.#discard(file);
  }

  /** `file` as the question showed it: what was typed after that stays. */
  async #discard(file: ChangedFileDto): Promise<void> {
    const { client, t, notify } = this.#host;
    const query = { lastStep: String(file.lastStep) };
    const result = await client.discardChangedFile({ params: { id: file.id }, query });
    if (!result.ok) {
      const { error } = result;
      const name = viewedName(file);
      if (error.kind === "api" && error.code === "CONFLICT")
        notify(t("unsavedList.typedSince", { name }), "error");
      else {
        const reason = error.kind === "api" ? error.message : error.kind;
        notify(t("unsavedList.failed", { reason: `${name}: ${reason}` }), "error");
      }
    }
    await this.#read();
  }

  /** Which files are open somewhere is not told by events, so the list is read again when it is shown. */
  #open(): void {
    this.#show({ asked: null });
    void this.#read();
  }

  #heard(signal: CoreSignal): void {
    if (signal.type === "resync") void this.#read();
    else if (signal.type === "event" && signal.message.type === "changedFile.changed") {
      this.#events += 1;
      this.#list = withChangedFile(this.#list, signal.message.payload);
      this.#changed();
    }
  }

  async #read(): Promise<void> {
    const events = this.#events;
    const result = await this.#host.client.listChangedFiles();
    if (!result.ok) return;
    // An event came meanwhile: the answer may be older than the list.
    if (events !== this.#events) return this.#read();
    this.#list = result.value.items;
    this.#inUse = new Set(result.value.inUse);
    this.#changed();
  }

  #show(shown: Shown | null): void {
    this.#shown = shown;
    this.#changed();
  }

  #changed(): void {
    for (const listener of this.#listeners) listener();
  }
}
