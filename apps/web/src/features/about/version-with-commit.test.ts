import { expect, it } from "vitest";
import { versionWithCommit } from "./use-about.ts";

it("names the commit beside the version only when both are of the same build and it is known", () => {
  expect(versionWithCommit("0.15.0-beta.5", "0.15.0-beta.5", "81598ad")).toBe("0.15.0-beta.5 (81598ad)");
  expect(versionWithCommit("0.15.0-beta.6", "0.15.0-beta.5", "81598ad")).toBe("0.15.0-beta.6");
  expect(versionWithCommit("dev", "dev", "")).toBe("dev");
});
