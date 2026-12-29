import { describe, expect, it } from "vitest";
import { type AppIdentity, appIdentity } from "./app-identity.ts";

describe("the identity of the desktop app", () => {
  const stable = appIdentity("stable");
  const beta = appIdentity("beta");

  it("of a release stays what is installed already", () => {
    expect(stable).toEqual({
      packageName: "fdash-desktop",
      productName: "fdash",
      appId: "io.github.fdash-app.fdash",
      windowsExecutable: "fdash",
      desktopName: "fdash.desktop",
      dataFolder: "fdash",
    });
  });

  it("of a beta shares nothing with it", () => {
    const fields = Object.keys(stable) as (keyof AppIdentity)[];
    const taken = new Set(fields.map((field) => stable[field].toLowerCase()));
    for (const field of fields) {
      expect(beta[field].toLowerCase(), field).not.toBe(stable[field].toLowerCase());
      expect(taken, field).not.toContain(beta[field].toLowerCase());
    }
  });

  it("has names that every system takes for a file", () => {
    for (const { productName, ...names } of [stable, beta]) {
      expect(productName).toMatch(/^[a-z]+( [a-z]+)*$/);
      for (const name of Object.values(names)) expect(name).toMatch(/^[a-z][a-z.-]*[a-z]$/);
    }
  });
});
