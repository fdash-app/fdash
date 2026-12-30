import { API_VERSION } from "@fdash-app/contracts";
import type { CoreSignal } from "@fdash-app/web-core";
import { describe, expect, it } from "vitest";
import { fakeSignalWindow } from "../test-support/fake-signal-window.ts";
import { onWakeUp } from "./window-signals.ts";
import { BrowserEventStream, eventsUrl, type SocketLike } from "./ws-event-stream.ts";

class FakeSocket implements SocketLike {
  onopen: (() => void) | null = null;
  onmessage: ((event: { readonly data: unknown }) => void) | null = null;
  onclose: (() => void) | null = null;
  readonly sent: unknown[] = [];
  closed = false;

  send(data: string): void {
    this.sent.push(JSON.parse(data));
  }

  close(): void {
    this.closed = true;
    this.onclose?.();
  }

  receive(message: unknown): void {
    this.onmessage?.({ data: typeof message === "string" ? message : JSON.stringify(message) });
  }
}

const welcome = (startId: string) => ({
  seq: 0,
  type: "welcome",
  version: 1,
  payload: { apiVersion: "1.0.0", build: "b1", startId, resumed: false },
});

function setup() {
  const sockets: FakeSocket[] = [];
  const timers: { run: () => void; ms: number }[] = [];
  const cleared: unknown[] = [];
  const window = fakeSignalWindow();
  let watching = 0;
  const stream = new BrowserEventStream({
    url: "ws://fdash/api/v1/events",
    createSocket: () => {
      const socket = new FakeSocket();
      sockets.push(socket);
      return socket;
    },
    setTimer: (run, ms) => timers.push({ run, ms }),
    clearTimer: (timer) => cleared.push(timer),
    random: () => 1,
    onWakeUp: (wake) => {
      const stop = onWakeUp(wake, window.view);
      watching += 1;
      return () => {
        watching -= 1;
        stop();
      };
    },
  });
  const signals: string[] = [];
  const record = (signal: CoreSignal) =>
    signals.push(
      signal.type === "event"
        ? `${signal.message.type} ${signal.message.seq}`
        : signal.type === "connection"
          ? `connected ${String(signal.connected)}`
          : signal.type,
    );
  return { stream, sockets, timers, cleared, window, watching: () => watching, signals, record };
}

describe("BrowserEventStream", () => {
  it("says hello, reloads state on welcome and delivers events", () => {
    const { stream, sockets, signals, record } = setup();
    const versions: unknown[] = [];
    stream.onVersions((seen) => versions.push(seen));
    stream.subscribe(record);
    const socket = sockets[0] as FakeSocket;
    socket.onopen?.();
    expect(socket.sent).toEqual([{ type: "hello", apiVersion: API_VERSION }]);
    socket.receive(welcome("s1"));
    socket.receive({ seq: 1, type: "settings.changed", version: 1, payload: { revision: 4 } });
    expect(signals).toEqual(["connected true", "resync", "settings.changed 1"]);
    expect(versions).toEqual([{ apiVersion: "1.0.0", build: "b1" }]);
  });

  it("reports what the window shows once it is welcome, and again after a reconnect", () => {
    const { stream, sockets, timers, record } = setup();
    stream.subscribe(record);
    const path = { rootId: "media", segments: ["a.iso"] };
    stream.reportMountsInUse([path]);
    stream.reportChangedFilesInUse(["c1"]);
    const [mounts, files] = [
      { type: "mounts.inUse", paths: [path] },
      { type: "changedFiles.inUse", ids: ["c1"] },
    ];
    const first = sockets[0] as FakeSocket;
    first.onopen?.();
    expect(first.sent).toHaveLength(1);
    first.receive(welcome("s1"));
    expect(first.sent.slice(1)).toEqual([mounts, files]);
    stream.reportMountsInUse([]);
    expect(first.sent.at(-1)).toEqual({ type: "mounts.inUse", paths: [] });
    first.onclose?.();
    timers[0]?.run();
    const second = sockets[1] as FakeSocket;
    second.onopen?.();
    second.receive(welcome("s2"));
    expect(second.sent.slice(1)).toEqual([files]);
  });

  it("reconnects with backoff, resuming from the last event, and stops with the last listener", () => {
    const { stream, sockets, timers, signals, record } = setup();
    const stop = stream.subscribe(record);
    const first = sockets[0] as FakeSocket;
    first.onopen?.();
    first.receive(welcome("s1"));
    first.receive({ seq: 1, type: "plugins.changed", version: 1, payload: {} });
    first.onclose?.();
    expect(signals.at(-1)).toBe("connected false");
    expect(timers.map((timer) => timer.ms)).toEqual([500]);
    timers[0]?.run();
    const second = sockets[1] as FakeSocket;
    second.onopen?.();
    expect(second.sent).toEqual([{ type: "hello", apiVersion: API_VERSION, lastSeq: 1, startId: "s1" }]);
    second.receive("not json");
    expect(second.closed).toBe(true);
    expect(timers.map((timer) => timer.ms)).toEqual([500, 1000]);
    stop();
    timers[1]?.run();
    expect(sockets).toHaveLength(2);
  });
});

describe("BrowserEventStream woken up", () => {
  /** A stream that lost its connection and several attempts since, so it waits for 4 s. */
  function waiting() {
    const context = setup();
    const stop = context.stream.subscribe(context.record);
    for (let lost = 0; lost < 4; lost += 1) {
      context.sockets.at(-1)?.onclose?.();
      if (lost < 3) context.timers.at(-1)?.run();
    }
    expect(context.timers.at(-1)?.ms).toBe(4000);
    return { ...context, stop };
  }

  it("tries at once when the network is back, and the delays begin anew", () => {
    const { sockets, timers, cleared, window } = waiting();
    window.online();
    expect(sockets).toHaveLength(5);
    expect(cleared).toEqual([timers.length]);
    sockets[4]?.onclose?.();
    expect(timers.at(-1)?.ms).toBe(500);
  });

  it("tries at once when the page is shown again, not when it is hidden", () => {
    const { sockets, window } = waiting();
    window.show("hidden");
    expect(sockets).toHaveLength(4);
    window.show("visible");
    expect(sockets).toHaveLength(5);
  });

  it("makes one attempt of many events, and none beside one under way", () => {
    const { sockets, timers, window } = waiting();
    const before = timers.length;
    window.online();
    window.show("visible");
    window.online();
    expect(sockets).toHaveLength(5);
    sockets[4]?.onopen?.();
    window.online();
    expect(sockets).toHaveLength(5);
    expect(sockets[4]?.closed).toBe(false);
    expect(timers).toHaveLength(before);
  });

  it("leaves a connection that stands alone", () => {
    const { sockets, window } = waiting();
    window.online();
    const socket = sockets[4] as FakeSocket;
    socket.onopen?.();
    socket.receive(welcome("s1"));
    window.online();
    window.show("visible");
    expect(sockets).toHaveLength(5);
    expect(socket.closed).toBe(false);
  });

  it("stops listening when the stream is closed, and listens once when it is opened again", () => {
    const { stream, sockets, window, watching, record, stop } = waiting();
    expect(watching()).toBe(1);
    stop();
    expect(watching()).toBe(0);
    window.online();
    window.show("visible");
    expect(sockets).toHaveLength(4);
    stream.subscribe(record);
    stream.subscribe(() => undefined);
    expect(watching()).toBe(1);
  });
});

describe("eventsUrl", () => {
  it("follows the page's scheme and the API base of the HTTP client", () => {
    expect(eventsUrl("http://host:8080/app?x=1#y")).toBe("ws://host:8080/api/v1/events");
    expect(eventsUrl("https://host/")).toBe("wss://host/api/v1/events");
    expect(eventsUrl("https://host/", "/fdash")).toBe("wss://host/fdash/api/v1/events");
    expect(eventsUrl("http://page/", "https://api.example")).toBe("wss://api.example/api/v1/events");
  });
});
