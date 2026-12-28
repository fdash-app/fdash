import { createServer } from "node:net";

/**
 * Where ports are taken from. No system gives a port from here on its own (Linux gives them from 32768, macOS and Windows from 49152;
 * Windows with Hyper-V from 1024 up to about 15000), so no connection of another program takes one between this answer and the start of
 * a server. `fetch` refuses none of them.
 */
export const PORTS = { from: 20_000, to: 31_999 } as const;

const given = new Set<number>();

/** A free port of the loopback address: by chance, so that runs side by side hardly meet, and never the same twice. */
export async function freePort(): Promise<number> {
  for (;;) {
    const port = PORTS.from + Math.floor(Math.random() * (PORTS.to - PORTS.from + 1));
    if (given.has(port) || !(await isFree(port))) continue;
    given.add(port);
    return port;
  }
}

function isFree(port: number): Promise<boolean> {
  const server = createServer();
  return new Promise((resolve) => {
    server.once("error", () => resolve(false));
    server.listen(port, "127.0.0.1", () => server.close(() => resolve(true)));
  });
}
