import { describe, expect, it } from "vitest";
import { dataFolderOf } from "./data-folder.ts";

describe("the data folder of a packaged app", () => {
  it("is what the package names", () => {
    expect(dataFolderOf({ name: "fdash-desktop", dataFolder: "fdash" })).toBe("fdash");
    expect(dataFolderOf({ name: "fdash-beta", dataFolder: "fdash-beta" })).toBe("fdash-beta");
  });

  it("is never guessed", () => {
    for (const manifest of [
      undefined,
      null,
      {},
      { dataFolder: 1 },
      { dataFolder: "" },
      { dataFolder: "../fdash" },
    ])
      expect(() => dataFolderOf(manifest)).toThrow("does not name its data folder");
  });
});
