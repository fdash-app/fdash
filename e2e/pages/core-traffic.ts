import { expect, type Page, type Route, type WebSocketRoute } from "@playwright/test";

/** Control over the live event connection of a page (see `FdashApp.interceptLiveEvents`). */
export interface LiveEvents {
  readonly hold: () => void;
  readonly drop: () => Promise<void>;
  readonly restore: () => void;
  readonly expectReconnectAttempt: () => Promise<void>;
  /** Moves the page's clock until the page waits 15 s or more before it tries to connect again. */
  readonly waitLong: () => Promise<void>;
  /** The page connected once more after `drop`, within the usual time of an expectation. */
  readonly expectConnectedAgain: () => Promise<void>;
}

/** Requests to the core held by a test (see `FdashApp.holdRequests`). */
export interface HeldRequests {
  /** Waits until the page sent at least one request that is now held. */
  readonly expectHeld: () => Promise<void>;
  /** Stops holding: held requests go on to the core (one the page gave up on is dropped). */
  readonly release: () => Promise<void>;
}

/** Whether file content is read there: by a viewer's page (`/public/files/content`) or by the app itself (`/fs/content`). */
const readsContent = (url: URL) => /^\/api\/v1\/(public\/files|fs)\/content$/.test(url.pathname);

/**
 * The page's traffic with the core, routed through the test: the live event connection held or
 * dropped, requests held or failed, responses that report a newer server build.
 */
export class CoreTraffic {
  readonly #page: Page;

  constructor(page: Page) {
    this.#page = page;
  }

  /** A plugin tells the page to remember something of its screen (call before {@link open}; it routes nothing). */
  async askedToRemember(): Promise<void> {
    const events = await this.#page.waitForEvent("websocket", (socket) => socket.url().includes("/api/"));
    await events.waitForEvent("framereceived", ({ payload }) => payload.includes('"name":"remember"'));
  }

  /**
   * Routes the live event WebSocket through the test (call before {@link open}). `hold` stops
   * passing the core's events to the page (the page misses them, the connection stays up);
   * `drop` closes the page's connection and refuses new ones until `restore`;
   * `expectReconnectAttempt` waits until the page tried to connect again meanwhile.
   */
  async interceptLiveEvents(): Promise<LiveEvents> {
    let held = false;
    let dropped = false;
    let refused = 0;
    let again = 0;
    const open = new Set<WebSocketRoute>();
    await this.#page.routeWebSocket(/\/api\/v1\/events$/, (socket) => {
      if (dropped) {
        refused += 1;
        void socket.close({ code: 1011, reason: "dropped by test" });
        return;
      }
      open.add(socket);
      again += 1;
      const server = socket.connectToServer();
      socket.onMessage((message) => server.send(message));
      server.onMessage((message) => {
        if (!held) socket.send(message);
      });
      socket.onClose(() => {
        open.delete(socket);
        void server.close();
      });
      server.onClose(() => {
        open.delete(socket);
        void socket.close();
      });
    });
    return {
      hold: () => {
        held = true;
      },
      drop: async () => {
        dropped = true;
        refused = 0;
        again = 0;
        for (const socket of [...open]) await socket.close({ code: 1011, reason: "dropped by test" });
      },
      restore: () => {
        dropped = false;
      },
      expectReconnectAttempt: async () => {
        await expect.poll(() => refused, { timeout: 10_000 }).toBeGreaterThan(0);
      },
      // The delay doubles from half a second with each attempt: after the sixth refusal it is 30 s, less up to half.
      waitLong: async () => {
        const attempts = async () => {
          await this.#page.clock.runFor(1000);
          return refused;
        };
        await expect.poll(attempts, { intervals: [100], timeout: 30_000 }).toBeGreaterThanOrEqual(6);
      },
      expectConnectedAgain: async () => {
        await expect.poll(() => again).toBeGreaterThan(0);
      },
    };
  }

  /**
   * Lets a test cut the connection with the core, that of the browser's other windows too (call before {@link open}): `lose` ends
   * the live event connections and fails every request until `restore`.
   */
  async interceptEverything(): Promise<{ readonly lose: () => Promise<void>; readonly restore: () => void }> {
    const context = this.#page.context();
    const open = new Set<WebSocketRoute>();
    let isLost = false;
    await context.route("**/api/v1/**", (route) => (isLost ? route.abort() : route.fallback()));
    await context.routeWebSocket(/\/api\/v1\/events$/, (socket) => {
      if (isLost) {
        void socket.close({ code: 1011, reason: "dropped by test" });
        return;
      }
      open.add(socket);
      const server = socket.connectToServer();
      socket.onMessage((message) => server.send(message));
      server.onMessage((message) => socket.send(message));
      socket.onClose(() => {
        open.delete(socket);
        void server.close();
      });
      server.onClose(() => {
        open.delete(socket);
        void socket.close({ code: 1011, reason: "closed by the core" });
      });
    });
    return {
      lose: async () => {
        isLost = true;
        for (const socket of [...open]) await socket.close({ code: 1011, reason: "dropped by test" });
      },
      restore: () => {
        isLost = false;
      },
    };
  }

  /**
   * Holds the page's requests to the core API path `path` (for example `/plans/transfer`): they
   * get no answer, like a stuck proxy or a hung mount, until `release`.
   */
  holdRequests(path: string): Promise<HeldRequests> {
    return this.#hold((url) => url.pathname === `/api/v1${path}`);
  }

  /**
   * Holds the reads of file content in the same way, those of a viewer's page and those of the app itself; with
   * `fromByte` only those of what lies behind.
   */
  holdContentReads(fromByte = 0): Promise<HeldRequests> {
    return this.#hold(readsContent, (range) => Number(/^bytes=(\d+)-/.exec(range)?.[1] ?? 0) >= fromByte);
  }

  /**
   * Holds the scripts of viewer pages (their bundles, not the SDK's head script), so a page is
   * drawn but never connects to fdash until `release`: what it shows then comes from its URL alone.
   */
  holdPageScripts(): Promise<HeldRequests> {
    return this.#hold((url) =>
      /\/plugins\/[^/]+\/[^/]+\/assets\/dist\/ui\/assets\/[^/]+\.js$/.test(url.pathname),
    );
  }

  /** Holds the code that shows a text, which is loaded ahead or with the first one. */
  holdTextCode(): Promise<HeldRequests> {
    return this.#hold((url) => /^\/assets\/text-part-[^/]+\.js$/.test(url.pathname));
  }

  async #hold(
    matches: (url: URL) => boolean,
    isMeant: (range: string) => boolean = () => true,
  ): Promise<HeldRequests> {
    const held: Route[] = [];
    const hold = (route: Route) => {
      if (!isMeant(route.request().headers().range ?? "")) return route.fallback();
      held.push(route);
      return undefined;
    };
    await this.#page.route(matches, hold);
    return {
      expectHeld: async () => {
        await expect.poll(() => held.length).toBeGreaterThan(0);
      },
      release: async () => {
        await this.#page.unroute(matches, hold);
        // A request the page aborted meanwhile cannot go on any more.
        for (const route of held.splice(0)) await route.continue().catch(() => undefined);
      },
    };
  }

  /**
   * Answers the page's requests to the core API path `path` with an fdash error `code` whose
   * server text the page must never show (call before {@link open}), until `restore`.
   */
  async failRequests(path: string, code: string): Promise<{ readonly restore: () => Promise<void> }> {
    const matches = (url: URL) => url.pathname === `/api/v1${path}`;
    const fail = (route: Route) =>
      route.fulfill({
        status: 500,
        contentType: "application/json",
        body: JSON.stringify({ error: { code, message: "Server text that is never shown" } }),
      });
    await this.#page.route(matches, fail);
    return { restore: () => this.#page.unroute(matches, fail) };
  }

  /**
   * Makes every core response report a newer server build than the page's, so the page offers a
   * reload (call before {@link open}).
   */
  async reportNewerServerBuild(): Promise<void> {
    await this.#page.route(
      (url) => url.pathname.startsWith("/api/v1/"),
      async (route) => {
        const response = await route.fetch();
        await route.fulfill({ response, headers: { ...response.headers(), "x-fdash-build": "newer-build" } });
      },
    );
  }

  /** Every request of the page takes `latencyMs` longer from now on, as over a slow network. */
  async slowDown(latencyMs: number): Promise<void> {
    const session = await this.#page.context().newCDPSession(this.#page);
    await session.send("Network.enable");
    await session.send("Network.emulateNetworkConditions", {
      offline: false,
      latency: latencyMs,
      downloadThroughput: -1,
      uploadThroughput: -1,
    });
  }

  /**
   * Slows the page's uploads to about `bytesPerSecond` (Chromium's network throttling), so a test
   * can act while a file is on its way; `restore` lifts it.
   */
  async throttleUploads(bytesPerSecond: number): Promise<{ readonly restore: () => Promise<void> }> {
    const session = await this.#page.context().newCDPSession(this.#page);
    await session.send("Network.enable");
    await session.send("Network.emulateNetworkConditions", {
      offline: false,
      latency: 0,
      downloadThroughput: -1,
      uploadThroughput: bytesPerSecond,
    });
    return {
      restore: async () => {
        await session.send("Network.emulateNetworkConditions", {
          offline: false,
          latency: 0,
          downloadThroughput: -1,
          uploadThroughput: -1,
        });
        await session.detach();
      },
    };
  }

  /**
   * Fails the reads of file content (what viewer pages fetch by capability URL and what the app reads itself) as a
   * dropped connection would, until `restore` (m6-plan item 16); with `byte` only the reads of a part that has it.
   */
  async dropContentReads(byte?: number): Promise<{ readonly restore: () => Promise<void> }> {
    const matches = readsContent;
    const drop = (route: Route) => {
      const [begin = 0, end = Number.POSITIVE_INFINITY] = (route.request().headers().range ?? "")
        .replace("bytes=", "")
        .split("-")
        .filter((part) => part !== "")
        .map(Number);
      const isMeant = byte === undefined || (begin <= byte && byte <= end);
      return isMeant ? route.abort("connectionreset") : route.fallback();
    };
    await this.#page.route(matches, drop);
    return { restore: () => this.#page.unroute(matches, drop) };
  }

  /**
   * Fails the changes (`PATCH`) sent to the core API path `path` as a lost connection would, until `restore`; reading
   * works on.
   */
  async dropChanges(path: string): Promise<{ readonly restore: () => Promise<void> }> {
    const matches = (url: URL) => url.pathname === `/api/v1${path}`;
    const drop = (route: Route) =>
      route.request().method() === "PATCH" ? route.abort("connectionreset") : route.continue();
    await this.#page.route(matches, drop);
    return { restore: () => this.#page.unroute(matches, drop) };
  }

  /**
   * The first content read (`/public/files/content`) from now on is answered 403, as the core answers a content
   * URL that has expired or that a restarted server no longer knows (with CORS, so a viewer page
   * sees the status); later reads go through. `expired()` says whether it happened.
   */
  async expireContentUrlOnce(): Promise<{ readonly expired: () => boolean }> {
    let expired = false;
    await this.#page.route(
      (url) => url.pathname === "/api/v1/public/files/content",
      async (route) => {
        if (expired || route.request().method() === "OPTIONS") {
          await route.continue();
          return;
        }
        expired = true;
        await route.fulfill({
          status: 403,
          headers: { "access-control-allow-origin": "*" },
          contentType: "application/json",
          body: JSON.stringify({ code: "PERMISSION_DENIED", message: "This link has expired." }),
        });
      },
    );
    return { expired: () => expired };
  }

  /**
   * The core tells volume names (root id to name) for its roots, as that of the desktop app does for drives
   * (call before {@link open}).
   */
  async nameVolumes(names: Readonly<Record<string, string>>): Promise<void> {
    await this.#page.route(
      (url) => url.pathname === "/api/v1/roots",
      async (route) => {
        const response = await route.fetch();
        const body = (await response.json()) as { roots: { path: { rootId: string } }[] };
        const roots = body.roots.map((root) => {
          const volumeName = names[root.path.rootId];
          return volumeName === undefined ? root : { ...root, volumeName };
        });
        await route.fulfill({ response, json: { ...body, roots } });
      },
    );
  }

  /** The core says of every file it is asked about that its content is of this type, until `restore`. */
  async answerProbe(contentType: string): Promise<{ readonly restore: () => Promise<void> }> {
    const matches = (url: URL) => url.pathname === "/api/v1/fs/hints";
    const answer = async (route: Route) => {
      const { items } = route.request().postDataJSON() as { items: unknown[] };
      await route.fulfill({ json: { items: items.map(() => ({ contentType })) } });
    };
    await this.#page.route(matches, answer);
    return { restore: () => this.#page.unroute(matches, answer) };
  }

  /** Counts the page's requests to the core API path `path` from now on (call `count()` to read). */
  async countRequests(path: string): Promise<{ readonly count: () => number }> {
    let count = 0;
    await this.#page.route(
      (url) => url.pathname === `/api/v1${path}`,
      async (route) => {
        count += 1;
        await route.continue();
      },
    );
    return { count: () => count };
  }
}
