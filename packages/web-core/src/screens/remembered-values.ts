import type { ErrorBody } from "@fdash-app/contracts";
import type { CoreClient } from "../ports/core-client.ts";
import { errorBody } from "./last-words.ts";
import type { Schedule } from "./outbox.ts";

/** What changes within this time goes together. */
const GATHER_MS = 500;
/** When the core was not reached. */
const AGAIN_MS = 2_000;

interface RememberedDeps {
  readonly client: Pick<CoreClient, "rememberOnScreen" | "forgetOnScreen">;
  readonly pluginId: string;
  readonly screenId: string;
  readonly schedule: Schedule;
}

type Values = Readonly<Record<string, unknown>>;
type Written = ErrorBody | null;

/** Changes on their way, and who waits to hear of them. */
interface Batch {
  readonly values: Values;
  readonly told: readonly ((written: Written) => void)[];
}

/** Hands the values that a screen remembers to the core: those that changed, together, one request after another. */
export class RememberedValues {
  readonly #deps: RememberedDeps;
  #waiting: Batch | undefined;
  #sent: Batch | undefined;
  /** The request on its way. */
  #running: Promise<void> | undefined;
  #cancelTimer: (() => void) | undefined;

  constructor(deps: RememberedDeps) {
    this.#deps = deps;
  }

  /** Answers once the core has them, or why it does not take them. */
  add(values: Values): Promise<Written> {
    return new Promise((resolve) => {
      this.#waiting = joined(this.#waiting, { values, told: [resolve] });
      this.#cancelTimer ??= this.#deps.schedule(GATHER_MS, () => void this.flush());
    });
  }

  /** Sends what waits now, and what was added meanwhile; it ends when that was tried once. */
  async flush(): Promise<void> {
    while (this.#running !== undefined) await this.#running;
    const batch = this.#takeWaiting();
    if (batch === undefined) return;
    this.#sent = batch;
    this.#running = this.#send(batch);
    await this.#running;
  }

  /** The page goes away now, and with it perhaps the request on its way: all goes once more, with a request that stays. */
  sendLast(): void {
    const batch = joined(this.#sent, this.#takeWaiting());
    if (batch !== undefined) void this.#write(batch.values, true);
  }

  /** The core forgets all of them for this kind of device, with what still waits here. */
  async forget(): Promise<Written> {
    while (this.#running !== undefined) await this.#running;
    for (const tell of this.#takeWaiting()?.told ?? []) tell(null);
    const { client, pluginId, screenId } = this.#deps;
    const forgotten = await client.forgetOnScreen({ params: { id: pluginId, screenId } });
    return forgotten.ok ? null : errorBody(forgotten.error);
  }

  async #send(batch: Batch): Promise<void> {
    const written = await this.#write(batch.values);
    this.#running = undefined;
    this.#sent = undefined;
    if (!written.ok && written.error.kind === "network") {
      // What changed since then is newer.
      this.#waiting = joined(batch, this.#waiting);
      this.#cancelTimer ??= this.#deps.schedule(AGAIN_MS, () => void this.flush());
      return;
    }
    for (const tell of batch.told) tell(written.ok ? null : errorBody(written.error));
  }

  #write(values: Values, outlivesPage = false) {
    const { client, pluginId, screenId } = this.#deps;
    const body = { values: values as Parameters<typeof client.rememberOnScreen>[0]["body"]["values"] };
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

const joined = (before: Batch | undefined, now: Batch | undefined): Batch | undefined =>
  before === undefined || now === undefined
    ? (before ?? now)
    : { values: { ...before.values, ...now.values }, told: [...before.told, ...now.told] };
