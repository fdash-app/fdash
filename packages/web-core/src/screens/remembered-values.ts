import type { ErrorBody, ScreenCall } from "@fdash-app/contracts";
import type { ClientResult, CoreClient } from "../ports/core-client.ts";
import type { DeviceKind } from "../settings/device-kind.ts";
import { errorBody } from "./last-words.ts";
import type { Schedule } from "./outbox.ts";

/** What changes within this time goes together. */
const GATHER_MS = 500;
/** When the core was not reached. */
const AGAIN_MS = 2_000;
/** So long another version of a plugin waits for what the one before it had to remember. */
const HANDING_ON_MS = 2_000;

interface RememberedDeps {
  readonly client: Pick<CoreClient, "rememberOnScreen" | "forgetOnScreen" | "listRemembered">;
  readonly pluginId: string;
  readonly screenId: string;
  readonly schedule: Schedule;
  readonly device: () => DeviceKind;
}

type Remember = Pick<Extract<ScreenCall, { name: "remember" }>, "values" | "names">;
type Request = Parameters<RememberedDeps["client"]["rememberOnScreen"]>[0]["body"];
type Written = ErrorBody | null;

/** Changes on their way, by their names, and who waits to hear of them. */
interface Batch {
  readonly changed: ReadonlySet<string>;
  readonly told: readonly ((written: Written) => void)[];
}

/** Hands the values that a screen remembers to the core: those that changed, together, one request after another. */
export class RememberedValues {
  readonly #deps: RememberedDeps;
  /** The last value of each name that changed, and all names there are. A request that is sent again takes them from here. */
  #last: Remember = { values: {}, names: [] };
  #waiting: Batch | undefined;
  #sent: Batch | undefined;
  /** The request on its way. */
  #running: Promise<void> | undefined;
  #cancelTimer: (() => void) | undefined;
  #isEnding = false;
  /** What the version of the plugin before this one had to remember is on its way to the core. */
  #before: Promise<void> | undefined;

  constructor(deps: RememberedDeps) {
    this.#deps = deps;
  }

  /** Answers once the core has them, or why it does not take them. */
  add({ values, names }: Remember): Promise<Written> {
    return new Promise((resolve) => {
      this.#last = { values: { ...this.#last.values, ...values }, names };
      this.#wait({ changed: new Set(Object.keys(values)), told: [resolve] }, this.#isEnding ? 0 : GATHER_MS);
    });
  }

  /** Nothing more is done on the screen: what waits is sent now, and what still comes as soon as it does. */
  async end(): Promise<void> {
    this.#isEnding = true;
    await this.flush();
  }

  /** Sends what waits now, and what was added meanwhile; it ends when that was tried once. */
  async flush(): Promise<void> {
    while (this.#running !== undefined) await this.#running;
    const batch = this.#takeWaiting();
    if (batch === undefined) return;
    this.#sent = batch;
    this.#running = this.#write(batch).then((written) => {
      this.#running = undefined;
      this.#sent = undefined;
      this.#heard(batch, written);
    });
    await this.#running;
  }

  /** `stored` ends when the core has what the version of the plugin before this one had to remember. */
  goAfter(stored: Promise<void> | undefined): void {
    this.#before = stored;
  }

  /** The core can give the screen what it remembers. One that does not answer must not hold up the new version. */
  async ready(): Promise<void> {
    await this.flush();
    if (this.#before === undefined) return;
    let cancel = (): void => undefined;
    const enough = new Promise<void>((resolve) => {
      cancel = this.#deps.schedule(HANDING_ON_MS, resolve);
    });
    await Promise.race([this.#before, enough]);
    cancel();
    this.#before = undefined;
  }

  /** The page goes away now, and with it perhaps the request on its way: all goes once more, with a request that stays. */
  sendLast(): void {
    const batch = joined(this.#sent, this.#takeWaiting());
    // The browser may keep the page and show it again: then who waits hears of it all the same.
    if (batch !== undefined) void this.#write(batch, true).then((written) => this.#heard(batch, written));
  }

  /** The core forgets all of them for this kind of device, with what still waits here. */
  async forget(): Promise<Written> {
    while (this.#running !== undefined) await this.#running;
    for (const tell of this.#takeWaiting()?.told ?? []) tell(null);
    const { client, pluginId, screenId } = this.#deps;
    const forgotten = await client.forgetOnScreen({ params: { id: pluginId, screenId } });
    return forgotten.ok ? null : errorBody(forgotten.error);
  }

  /** Whether the core has some for this screen that `forget` takes. */
  async isAny(): Promise<boolean> {
    const { client, pluginId, screenId, device } = this.#deps;
    const own = device();
    const listed = await client.listRemembered({ params: { id: pluginId } });
    return listed.ok && listed.value.items.some((item) => item.screenId === screenId && item.device === own);
  }

  #heard(batch: Batch, written: ClientResult<null>): void {
    if (!written.ok && written.error.kind === "network") this.#wait(batch, AGAIN_MS);
    else for (const tell of batch.told) tell(written.ok ? null : errorBody(written.error));
  }

  #wait(batch: Batch, ms: number): void {
    this.#waiting = joined(this.#waiting, batch);
    if (ms === 0) void this.flush();
    else this.#cancelTimer ??= this.#deps.schedule(ms, () => void this.flush());
  }

  #write({ changed }: Batch, outlivesPage = false) {
    const { client, pluginId, screenId } = this.#deps;
    const { values, names } = this.#last;
    const now = Object.fromEntries([...changed].map((name) => [name, values[name]]));
    const body = { values: now as Request["values"], names };
    return client.rememberOnScreen({ params: { id: pluginId, screenId }, body }, { outlivesPage });
  }

  #takeWaiting(): Batch | undefined {
    this.#cancelTimer?.();
    this.#cancelTimer = undefined;
    const batch = this.#waiting;
    this.#waiting = undefined;
    return batch;
  }
}

const joined = (some: Batch | undefined, more: Batch | undefined): Batch | undefined =>
  some === undefined || more === undefined
    ? (some ?? more)
    : { changed: new Set([...some.changed, ...more.changed]), told: [...some.told, ...more.told] };
