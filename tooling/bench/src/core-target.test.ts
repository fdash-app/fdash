import { createServer } from "node:http";
import { expect, it } from "vitest";
import { waitForHealth } from "./core-target.ts";
import { freePort } from "./free-port.ts";

it("takes no answer of another core that got the port first", async () => {
  let asked = 0;
  const other = createServer((_request, response) => {
    asked += 1;
    response.setHeader("content-type", "application/json").end('{"status":"ok","version":"other"}');
  });
  const port = await freePort();
  await new Promise<void>((resolve) => other.listen(port, "127.0.0.1", resolve));
  const origin = `http://127.0.0.1:${port}`;
  expect(await waitForHealth(origin, 5_000, () => true, "other")).toBe("other");
  // The core ends because it cannot listen, a moment after the first answers.
  const alive = () => asked < 4;
  await expect(waitForHealth(origin, 5_000, alive, "own")).rejects.toThrow("exited before it became healthy");
  await new Promise((resolve) => other.close(resolve));
});
