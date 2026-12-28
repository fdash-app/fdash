import type { ErrorBody, ScreenMessage, ScreenUpdate, WsServerMessage } from "@fdash-app/contracts";
import type { ClientResult, CoreSignal } from "../ports/core-client.ts";
import type { NotForgotten, ScreenNews } from "../screens/notices.ts";
import { ScreenClient } from "../screens/screen-client.ts";
import type { ScreenClientDeps } from "../screens/screen-client-deps.ts";
import type { ScreenHost } from "../screens/screen-host.ts";

export const OK = { ok: true as const, value: undefined };
export const crash = (retryAfterMs?: number): ErrorBody => ({
  code: "PLUGIN_ERROR",
  message: "It ended",
  ...(retryAfterMs === undefined ? {} : { details: { retryAfterMs } }),
});

/** A core that notes what it is told, a clock moved by hand and a host that keeps a state. */
export class Bench {
  readonly opened: { session: string; state: unknown }[] = [];
  readonly closed: string[] = [];
  readonly sent: {
    session: string;
    messages: readonly ScreenMessage[];
    leaving?: boolean;
    seen?: boolean;
  }[] = [];
  state: unknown;
  /** What the next requests are answered with. */
  onOpen: ClientResult<undefined> = OK;
  onSend: ClientResult<undefined> = OK;
  answers:
    | ((messages: readonly ScreenMessage[]) => ClientResult<undefined> | Promise<ClientResult<undefined>>)
    | undefined;
  /** Values the core was given to remember, by request; an empty one stands for "forget". */
  readonly remembered: Readonly<Record<string, unknown>>[] = [];
  onRemember: ClientResult<undefined> = OK;
  /** The core has something that the screen remembers. */
  isRemembering: false | "computer" | "phone" = false;
  /** Told by fdash itself, after the tab was closed. */
  readonly told: (ScreenNews | NotForgotten)[] = [];
  /** Requests that go on without the page. */
  outlived = 0;
  #now = 0;
  #timers: { at: number; run: () => void }[] = [];
  #listener: (signal: CoreSignal) => void = () => undefined;
  readonly client: ScreenClient;

  constructor(host: Partial<ScreenHost> = {}) {
    let ids = 0;
    const client = {
      openPluginScreen: async ({ body }: { body: { session: string; opening: { state?: unknown } } }) => {
        this.opened.push({ session: body.session, state: body.opening.state });
        return this.onOpen;
      },
      sendScreenMessages: async (
        { body }: { body: Bench["sent"][number] },
        { outlivesPage }: { outlivesPage?: boolean },
      ) => {
        this.sent.push(body);
        if (outlivesPage === true) this.outlived += 1;
        return this.answers?.(body.messages) ?? this.onSend;
      },
      rememberOnScreen: async ({ body }: { body: { values: Readonly<Record<string, unknown>> } }) => {
        this.remembered.push(body.values);
        return this.onRemember;
      },
      forgetOnScreen: async () => {
        this.remembered.push({});
        return this.onRemember;
      },
      listRemembered: async () => ({
        ok: true,
        value: {
          items: this.isRemembering === false ? [] : [{ screenId: "demo.one", device: this.isRemembering }],
        },
      }),
      closePluginScreen: async ({ query }: { query: { session: string } }) => {
        this.closed.push(query.session);
        return OK;
      },
      subscribe: (listener: (signal: CoreSignal) => void) => {
        this.#listener = listener;
        return () => undefined;
      },
    };
    this.client = new ScreenClient({
      client: client as unknown as ScreenClientDeps["client"],
      pluginId: "demo",
      screenId: "demo.one",
      host: {
        whenRight: () => undefined,
        opening: () => ({ locale: "en", ...(this.state === undefined ? {} : { state: this.state }) }),
        saveState: (state: unknown) => {
          this.state = state ?? undefined;
          return null;
        },
        tell: (news: ScreenNews | NotForgotten) => void this.told.push(news),
        ...host,
      } as ScreenHost,
      schedule: (ms, run) => {
        const timer = { at: this.#now + ms, run };
        this.#timers.push(timer);
        return () => {
          this.#timers = this.#timers.filter((each) => each !== timer);
        };
      },
      device: () => "phone",
      newId: () => {
        ids += 1;
        return `s${ids}`;
      },
    });
  }

  tell(session: string, payload: { update?: ScreenUpdate; ended?: { error?: ErrorBody } }): void {
    const message = { type: "screen.changed", version: 1, seq: 1, payload: { session, ...payload } };
    this.#listener({ type: "event", message: message as WsServerMessage });
  }

  settingsChanged(pluginId: string): void {
    const message = { type: "plugin.settings.changed", version: 1, seq: 1, payload: { pluginId } };
    this.#listener({ type: "event", message: message as WsServerMessage });
  }

  connection(connected: boolean): void {
    this.#listener({ type: "connection", connected });
  }

  resync(): void {
    this.#listener({ type: "resync" });
  }

  draw(session: string, calls?: ScreenUpdate["calls"], version = 1): void {
    const elements: ScreenUpdate["elements"] = [
      { type: "screen", id: "root", children: ["0"] },
      { type: "textField", id: "0", label: "Name", value: "" },
    ];
    this.tell(session, {
      update: { version, answers: 0, whole: true, elements, ...(calls === undefined ? {} : { calls }) },
    });
  }

  answer(session: string, version: number, answers: number, value: string): void {
    const elements: ScreenUpdate["elements"] = [{ type: "textField", id: "0", label: "Name", value }];
    this.tell(session, { update: { version, answers, elements } });
  }

  async settle(): Promise<void> {
    for (let turn = 0; turn < 20; turn += 1) await Promise.resolve();
  }

  async pass(ms: number): Promise<void> {
    this.#now += ms;
    const due = this.#timers.filter(({ at }) => at <= this.#now);
    this.#timers = this.#timers.filter(({ at }) => at > this.#now);
    for (const { run } of due) run();
    await this.settle();
  }

  get phase() {
    return this.client.snapshot().phase;
  }

  get said() {
    return this.sent.flatMap(({ messages }) => messages);
  }
}

/** A screen that was opened and drawn. */
export async function started(host: Partial<ScreenHost> = {}): Promise<Bench> {
  const bench = new Bench(host);
  bench.client.start();
  await bench.settle();
  bench.draw("s1");
  return bench;
}
