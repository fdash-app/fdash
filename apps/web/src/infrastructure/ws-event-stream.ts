import { API_PREFIX, API_VERSION, type VfsPathDto, type WsClientMessage } from "@fdash-app/contracts";
import {
  type CoreSignal,
  type EventSequence,
  INITIAL_EVENT_SEQUENCE,
  readFrame,
  reconnectDelayMs,
  resumeFrom,
  type ServerVersions,
} from "@fdash-app/web-core";
import type { EventStream } from "./http-core-client.ts";

/**
 * The URL of `WS /api/v1/events` for a page at `pageUrl`, from the same base URL and API prefix the
 * HTTP client uses (`HttpCoreClientOptions.baseUrl`; `""` is the page's origin): `http` becomes
 * `ws`, `https` becomes `wss`.
 */
export function eventsUrl(pageUrl: string, baseUrl = ""): string {
  const url = new URL(`${baseUrl}${API_PREFIX}/events`, pageUrl);
  url.protocol = url.protocol === "https:" ? "wss:" : "ws:";
  url.hash = "";
  return url.href;
}

type InUse = Exclude<WsClientMessage, { readonly type: "hello" }>;

/** The most that the core takes in one message. */
const MOST_IN_USE = 200;

/** The parts of a browser `WebSocket` the stream uses (a fake in tests). */
export interface SocketLike {
  onopen: (() => void) | null;
  onmessage: ((event: { readonly data: unknown }) => void) | null;
  onclose: (() => void) | null;
  send(data: string): void;
  close(): void;
}

export interface BrowserEventStreamOptions {
  readonly url: string;
  readonly createSocket?: (url: string) => SocketLike;
  readonly setTimer?: (run: () => void, ms: number) => unknown;
  readonly clearTimer?: (timer: unknown) => void;
  readonly random?: () => number;
  /** Calls `wake` when waiting longer is pointless (`onWakeUp`); returns how to stop that. */
  readonly onWakeUp: (wake: () => void) => () => void;
}

/**
 * `WS /api/v1/events` in the browser (C4, ADR-0015): connects while anyone listens, sends `hello`
 * with the position to resume from, reads frames with `readFrame` and reconnects with backoff, which
 * a wake up cuts short.
 * Every reconnect ends in a `resync` signal (the server has no replay in v1), so listeners reload
 * their state over HTTP.
 */
export class BrowserEventStream implements EventStream {
  readonly #options: BrowserEventStreamOptions;
  readonly #listeners = new Set<(signal: CoreSignal) => void>();
  readonly #versionListeners: ((versions: ServerVersions) => void)[] = [];
  #socket: SocketLike | undefined;
  #sequence: EventSequence = INITIAL_EVENT_SEQUENCE;
  #attempt = 0;
  #timer: unknown;
  /** What this client shows, one message of each type. */
  readonly #inUse = new Map<InUse["type"], { readonly message: InUse; readonly isEmpty: boolean }>();
  #ready = false;
  #stopWakeUp: (() => void) | undefined;

  constructor(options: BrowserEventStreamOptions) {
    this.#options = options;
  }

  onVersions(listener: (versions: ServerVersions) => void): void {
    this.#versionListeners.push(listener);
  }

  reportMountsInUse(paths: readonly VfsPathDto[]): void {
    this.#report({ type: "mounts.inUse", paths: [...paths] }, paths.length === 0);
  }

  reportChangedFilesInUse(ids: readonly string[]): void {
    this.#report({ type: "changedFiles.inUse", ids: ids.slice(0, MOST_IN_USE) }, ids.length === 0);
  }

  #report(message: InUse, isEmpty: boolean): void {
    this.#inUse.set(message.type, { message, isEmpty });
    if (this.#ready) this.#send(message);
  }

  subscribe(listener: (signal: CoreSignal) => void): () => void {
    this.#listeners.add(listener);
    if (this.#listeners.size === 1) {
      this.#stopWakeUp = this.#options.onWakeUp(() => this.#wake());
      this.#connect();
    }
    return () => {
      this.#listeners.delete(listener);
      if (this.#listeners.size === 0) this.#disconnect();
    };
  }

  #connect(): void {
    const create = this.#options.createSocket ?? ((url) => new WebSocket(url) as unknown as SocketLike);
    const socket = create(this.#options.url);
    this.#socket = socket;
    socket.onopen = () =>
      socket.send(JSON.stringify({ type: "hello", apiVersion: API_VERSION, ...resumeFrom(this.#sequence) }));
    socket.onmessage = (event) => this.#receive(socket, event.data);
    socket.onclose = () => {
      if (this.#socket !== socket) return;
      this.#socket = undefined;
      this.#ready = false;
      this.#emit({ type: "connection", connected: false });
      this.#scheduleReconnect();
    };
  }

  #receive(socket: SocketLike, data: unknown): void {
    let message: unknown;
    try {
      message = typeof data === "string" ? (JSON.parse(data) as unknown) : undefined;
    } catch {
      message = undefined;
    }
    const outcome = readFrame(this.#sequence, message);
    this.#sequence = outcome.sequence;
    if (outcome.protocolError === true) {
      socket.close();
      return;
    }
    if (outcome.versions !== undefined) {
      this.#attempt = 0;
      // The server forgets what a connection showed when it ends: report it again after `welcome`.
      this.#ready = true;
      for (const { message, isEmpty } of this.#inUse.values()) if (!isEmpty) this.#send(message);
      this.#emit({ type: "connection", connected: true });
      for (const listener of this.#versionListeners) listener(outcome.versions);
    }
    for (const signal of outcome.signals) this.#emit(signal);
  }

  #send(message: InUse): void {
    this.#socket?.send(JSON.stringify(message));
  }

  #scheduleReconnect(): void {
    if (this.#listeners.size === 0) return;
    const delay = reconnectDelayMs(this.#attempt, (this.#options.random ?? Math.random)());
    this.#attempt += 1;
    const setTimer = this.#options.setTimer ?? ((run, ms) => setTimeout(run, ms));
    this.#timer = setTimer(() => {
      this.#timer = undefined;
      if (this.#listeners.size > 0 && this.#socket === undefined) this.#connect();
    }, delay);
  }

  /** Tries at once while waiting for the next attempt; a connection, made or under way, is left alone. */
  #wake(): void {
    if (this.#timer === undefined) return;
    this.#clearTimer();
    this.#attempt = 0;
    this.#connect();
  }

  #clearTimer(): void {
    if (this.#timer === undefined) return;
    (this.#options.clearTimer ?? ((timer) => clearTimeout(timer as ReturnType<typeof setTimeout>)))(
      this.#timer,
    );
    this.#timer = undefined;
  }

  #disconnect(): void {
    this.#stopWakeUp?.();
    this.#stopWakeUp = undefined;
    const socket = this.#socket;
    this.#socket = undefined;
    this.#ready = false;
    socket?.close();
    this.#clearTimer();
  }

  #emit(signal: CoreSignal): void {
    for (const listener of this.#listeners) listener(signal);
  }
}
