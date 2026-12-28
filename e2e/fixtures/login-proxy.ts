import { createServer, type IncomingMessage, request, type ServerResponse } from "node:http";
import type { AddressInfo } from "node:net";
import { E2E_PORT } from "./run-folders.ts";

/** What the login of {@link startLoginProxy} gives. */
const SESSION = { name: "session", value: "yes" };

export interface LoginProxy {
  /** Where fdash is behind it. */
  readonly origin: string;
  /** The cookie of who has logged in. */
  readonly session: { readonly name: string; readonly value: string; readonly url: string };
  close(): void;
}

/**
 * A proxy with a login in front of the server of the tests, as in `deploy/`: without its cookie every request is sent to a login page
 * on another origin (`localhost`). It passes no WebSocket.
 */
export async function startLoginProxy(): Promise<LoginProxy> {
  const server = createServer((asked, answer) => {
    const { port } = server.address() as AddressInfo;
    if (asked.headers.host === `localhost:${port}`) answer.end("Log in");
    else if (asked.headers.cookie?.includes(`${SESSION.name}=${SESSION.value}`) === true) pass(asked, answer);
    else answer.writeHead(302, { location: `http://localhost:${port}/` }).end();
  });
  await new Promise<void>((resolve) => server.listen(0, "127.0.0.1", resolve));
  const origin = `http://127.0.0.1:${(server.address() as AddressInfo).port}`;
  return {
    origin,
    session: { ...SESSION, url: origin },
    close: () => {
      server.close();
      server.closeAllConnections();
    },
  };
}

function pass(asked: IncomingMessage, answer: ServerResponse): void {
  const { url: path, method, headers } = asked;
  const passed = request({ host: "127.0.0.1", port: E2E_PORT, path, method, headers }, (given) => {
    answer.writeHead(given.statusCode ?? 502, given.headers);
    given.pipe(answer);
  });
  passed.on("error", () => answer.destroy());
  asked.pipe(passed);
}
