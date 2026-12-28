import { createServer } from "node:net";
import { describe, expect, it, vi } from "vitest";
import { freePort, PORTS } from "./free-port.ts";

/** The highest port that `fetch` never connects to (Fetch standard, "port blocking"). */
const LAST_BLOCKED_PORT = 10_080;
/** What `Math.random` answers for this port. */
const chanceOf = (port: number) => (port - PORTS.from + 0.5) / (PORTS.to - PORTS.from + 1);

describe("the ports a started core gets", () => {
  it("are apart from those that systems give and that fetch refuses", async () => {
    expect(PORTS.from).toBeGreaterThan(LAST_BLOCKED_PORT);
    const port = await freePort();
    expect(port).toBeGreaterThanOrEqual(PORTS.from);
    expect(port).toBeLessThanOrEqual(PORTS.to);
  });

  it("are neither in use nor given before", async () => {
    const [before, used, free] = [await freePort(), await freePort(), await freePort()];
    const server = createServer();
    await new Promise<void>((resolve) => server.listen(used, "127.0.0.1", resolve));
    vi.resetModules();
    const fresh = await import("./free-port.ts");
    const random = vi.spyOn(Math, "random");
    for (const port of [before, before, used, free]) random.mockReturnValueOnce(chanceOf(port));
    expect(await fresh.freePort()).toBe(before);
    expect(await fresh.freePort()).toBe(free);
    await new Promise((resolve) => server.close(resolve));
  });
});
