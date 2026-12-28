import type { ErrorBody, JobDto, ScreenMessage } from "@fdash-app/contracts";
import { frameJobs } from "../plugins/frame-jobs.ts";
import type { ScreenOption } from "../plugins/viewers.ts";
import { type Ended, leftOf } from "./carried.ts";
import type { HandedOver, HandOver } from "./leaving.ts";
import type { MovedBorders } from "./movable-borders.ts";
import { CLOSING_MS, type ScreenClient } from "./screen-client.ts";

/** A tab that shows a described screen. */
export interface ScreenTab {
  readonly tabId: string;
  readonly screen: ScreenOption;
  /** It is on screen now: a screen starts when it is seen first, and goes on behind other tabs. */
  readonly isShown: boolean;
}

/** The preview of a plan that shows now. */
export interface ScreenPreview {
  readonly planId: string;
  /** The user agreed, and the core has not answered yet, or it is a job. */
  readonly isAgreed: boolean;
}

const NONE_MOVED: MovedBorders = {};

type PlanState = Extract<ScreenMessage, { type: "plan" }>["state"];

/** The described screens that are open in this window, by their tabs, and what all of them hear of fdash. */
export class OpenScreens {
  readonly #open: (tab: ScreenTab) => ScreenClient;
  readonly #listeners = new Set<() => void>();
  #clients: ReadonlyMap<string, { readonly screen: ScreenOption; readonly client: ScreenClient }> = new Map();
  /** Those of closed tabs, as long as something typed in them waits for its answer. */
  #closing: readonly ScreenClient[] = [];
  /** Screens that came from another window and are not drawn here yet, by their tabs. */
  readonly #received = new Map<string, HandedOver>();
  /** Where the user put borders, by the tab and then by the name of the border (`drawnName`). It goes with the tab. */
  readonly #borders = new Map<string, MovedBorders>();
  #jobs: readonly JobDto[] = [];
  #preview: ScreenPreview | null = null;
  #isWindowSeen = true;
  /** The tabs on screen. */
  #shown: ReadonlySet<string> = new Set();

  constructor(open: (tab: ScreenTab) => ScreenClient) {
    this.#open = open;
  }

  readonly subscribe = (listener: () => void): (() => void) => {
    this.#listeners.add(listener);
    return () => this.#listeners.delete(listener);
  };

  readonly clientOf = (tabId: string): ScreenClient | undefined => this.#clients.get(tabId)?.client;

  /**
   * All tabs with a screen; those of other ones end. When the version of their plugin changed, the new one goes on with what was
   * typed. `openTabs`: every tab there is; one without its screen any more has lost its plugin.
   */
  keep(tabs: readonly ScreenTab[], openTabs: readonly string[] = []): void {
    const kept = new Map(this.#clients);
    const ended = new Map<string, Ended>();
    for (const [tabId, { screen, client }] of this.#clients) {
      const now = tabs.find((tab) => tab.tabId === tabId)?.screen;
      if (now?.id === screen.id && now.pluginVersion === screen.pluginVersion) continue;
      kept.delete(tabId);
      if (now?.id === screen.id) {
        ended.set(tabId, client.endForNext());
        continue;
      }
      client.close(openTabs.includes(tabId));
      this.#closing = [...this.#closing, client].filter(({ isFinished }) => !isFinished);
    }
    for (const tabId of this.#borders.keys())
      if (!tabs.some((tab) => tab.tabId === tabId)) this.#borders.delete(tabId);
    for (const tab of tabs) {
      const received = this.#received.get(tab.tabId);
      const comesRunning = received?.screen !== undefined || received?.typed !== undefined;
      const isWaitedFor = tab.isShown || comesRunning || ended.get(tab.tabId)?.left !== undefined;
      if (!isWaitedFor || kept.has(tab.tabId)) continue;
      const client = this.#open(tab);
      kept.set(tab.tabId, { screen: tab.screen, client });
      client.jobsChanged(frameJobs(this.#jobs, tab.screen.pluginId));
      if (received?.borders !== undefined) this.#borders.set(tab.tabId, received.borders);
      const typed = received?.typed === undefined ? {} : { left: leftOf(received.typed) };
      const before = ended.get(tab.tabId);
      client.start(received?.screen, before?.left === undefined ? { ...before, ...typed } : before);
      this.#received.delete(tab.tabId);
    }
    this.#shown = new Set(tabs.filter(({ isShown }) => isShown).map(({ tabId }) => tabId));
    this.#tellSeen(kept);
    const isSame =
      kept.size === this.#clients.size &&
      [...kept].every(([tabId, { client }]) => this.clientOf(tabId) === client);
    if (isSame) return;
    this.#clients = kept;
    for (const listener of this.#listeners) listener();
  }

  /** The window is minimised, or its page is behind another one, or it is seen again. */
  windowSeen(isSeen: boolean): void {
    this.#isWindowSeen = isSeen;
    this.#tellSeen(this.#clients);
  }

  #tellSeen(clients: ReadonlyMap<string, { readonly client: ScreenClient }>): void {
    for (const [tabId, { client }] of clients)
      client.seenChanged(this.#isWindowSeen && this.#shown.has(tabId));
  }

  /** Stops the screen of a tab for another window ({@link ScreenClient.handOver}). */
  async handOver(tabId: string, how: HandOver): Promise<HandedOver | undefined> {
    const client = this.clientOf(tabId);
    const left =
      client === undefined
        ? (await how.dialogs.whenNone(CLOSING_MS))
          ? {}
          : undefined
        : await client.handOver(how);
    const borders = this.#borders.get(tabId);
    return left === undefined || borders === undefined ? left : { ...left, borders };
  }

  /** The other window did not take it. */
  stay(tabId: string): void {
    this.clientOf(tabId)?.stay();
  }

  /** The other window has it. */
  release(tabId: string): void {
    this.clientOf(tabId)?.release();
    this.#borders.delete(tabId);
    const others = [...this.#clients].filter(([id]) => id !== tabId);
    this.#clients = new Map(others);
  }

  /** A tab that comes from another window goes on with its screen. */
  receive(tabId: string, screen: HandedOver): void {
    this.#received.set(tabId, screen);
  }

  readonly bordersOf = (tabId: string): MovedBorders => this.#borders.get(tabId) ?? NONE_MOVED;

  /** The user moved borders; `undefined`: one is back where the plugin wants it. */
  moveBorders(tabId: string, moved: Readonly<Record<string, number | undefined>>): void {
    const all = Object.entries({ ...this.bordersOf(tabId), ...moved });
    this.#borders.set(
      tabId,
      Object.fromEntries(all.filter((one): one is [string, number] => one[1] !== undefined)),
    );
    for (const listener of this.#listeners) listener();
  }

  /**
   * What takes the screen of a tab back to how its plugin made it: the borders the user moved and what it remembers on this kind of
   * device. `undefined` for a tab without a screen that was opened. It answers why something is still remembered.
   */
  resetOf(tabId: string): (() => Promise<ErrorBody | null>) | undefined {
    const client = this.clientOf(tabId);
    if (client === undefined) return undefined;
    return () => {
      this.#borders.delete(tabId);
      for (const listener of this.#listeners) listener();
      return client.resetRemembered();
    };
  }

  /** The list of jobs came again. */
  jobsChanged(jobs: readonly JobDto[]): void {
    this.#jobs = jobs;
    for (const { screen, client } of this.#clients.values())
      client.jobsChanged(frameJobs(jobs, screen.pluginId));
  }

  localeChanged(locale: string): void {
    for (const { client } of this.#clients.values()) client.tell({ type: "locale", locale });
  }

  previewChanged(preview: ScreenPreview | null): void {
    const before = this.#preview;
    this.#preview = preview;
    if (before?.planId === preview?.planId) return;
    // It goes away while the core answers only when that was a job.
    if (before !== null) this.planChanged(before.planId, before.isAgreed ? "started" : "closed");
    if (preview !== null) this.planChanged(preview.planId, "shown");
  }

  /** Told to all of them: a screen passes over a plan that it does not wait for. */
  planChanged(planId: string, state: PlanState): void {
    for (const { client } of this.#clients.values()) client.tell({ type: "plan", planId, state });
  }

  /** Something typed in one of them cannot be sent yet. */
  get isAhead(): boolean {
    return this.#all.some(({ isAhead }) => isAhead);
  }

  /** The page goes away now. */
  sendLast(): void {
    for (const client of this.#all) client.sendLast();
  }

  /** The page went away and is shown again as it was. */
  comeBack(): void {
    for (const client of this.#all) client.comeBack();
  }

  get #all(): readonly ScreenClient[] {
    return [
      ...[...this.#clients.values()].map(({ client }) => client),
      ...this.#closing.filter(({ isFinished }) => !isFinished),
    ];
  }

  closeAll(): void {
    this.keep([]);
  }
}
