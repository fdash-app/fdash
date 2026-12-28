// @vitest-environment happy-dom
import { afterEach, describe, expect, it, vi } from "vitest";
import { browserPlatform } from "./browser-platform.ts";

describe("a connection to load nothing ahead on", () => {
  afterEach(() => vi.unstubAllGlobals());

  it.each([
    [undefined, false],
    [{ effectiveType: "4g" }, false],
    [{ saveData: true, effectiveType: "4g" }, true],
    [{ effectiveType: "3g" }, true],
    [{ effectiveType: "2g" }, true],
    [{ effectiveType: "slow-2g" }, true],
  ])("%o: %s", (connection, saves) => {
    vi.stubGlobal("navigator", { connection });
    expect(browserPlatform.savesData()).toBe(saves);
  });
});
