import type { TabLuggage } from "@fdash-app/contracts";

/**
 * What a window has of a tab besides its data (ADR-0038, amendment of 2026-12-26): a running screen, jobs, scroll places. Both ends
 * of the hand-over have one.
 */
export interface TabCarrier {
  /** Stops what runs in the tab, so that another window can go on with it, or answers why it has to stay: nothing has changed then. */
  pack(tabId: string): Promise<TabLuggage | PackFailure>;
  /** Whether it can still go: nothing was typed since that only this window has. */
  isFree(tabId: string): boolean;
  /** The other window did not take the tab: it goes on here. */
  stay(tabId: string): void;
  /** The other window has it. */
  release(tabId: string): void;
  /** The tab came from another window, and is not drawn yet. */
  receive(tabId: string, luggage: TabLuggage): void;
}

/** `busy`: its plugin has not answered everything; `unkept`: the core does not have everything that was typed. */
export type PackFailure = "busy" | "unkept";

export const NO_LUGGAGE: TabLuggage = { places: [], jobs: [] };
