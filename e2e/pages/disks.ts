import type { Page, WebSocketRoute } from "@playwright/test";

/** A disk the test plugs in and takes out: one of the folders of the e2e core, told as a removable disk. */
export interface Disk {
  readonly pull: () => void;
  readonly plug: () => void;
}

/**
 * Disks that come and go (ADR-0066), as the page sees them: `GET /roots` leaves a pulled disk out, and the core
 * says `roots.changed`. The e2e core has folders only, so both are told by the test (call before `open`).
 */
export async function removableDisk(page: Page, rootId: string): Promise<Disk> {
  let isPulled = false;
  // The number of the last event the page got, and how many of them the test added.
  let last = 0;
  let added = 0;
  const open = new Set<WebSocketRoute>();
  await page.route(
    (url) => url.pathname === "/api/v1/roots",
    async (route) => {
      const response = await route.fetch();
      const body = (await response.json()) as { roots: { path: { rootId: string } }[] };
      const roots = body.roots.flatMap((root) => {
        if (root.path.rootId !== rootId) return [root];
        return isPulled ? [] : [{ ...root, kind: "removable" }];
      });
      await route.fulfill({ response, json: { ...body, roots } });
    },
  );
  await page.routeWebSocket(/\/api\/v1\/events$/, (socket) => {
    open.add(socket);
    const server = socket.connectToServer();
    socket.onMessage((message) => server.send(message));
    server.onMessage((message) => {
      const event = JSON.parse(String(message)) as { seq: number };
      last = event.seq + added;
      socket.send(JSON.stringify({ ...event, seq: last }));
    });
  });
  const tell = (pulled: boolean) => {
    isPulled = pulled;
    added += 1;
    last += 1;
    for (const socket of open) {
      socket.send(JSON.stringify({ seq: last, type: "roots.changed", version: 1, payload: {} }));
    }
  };
  return { pull: () => tell(true), plug: () => tell(false) };
}
