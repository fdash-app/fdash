import { describe, expect, it } from "vitest";
import { packagesOf, packagesOfRun } from "./packages.ts";

const names = (packages: readonly { readonly artifact: string }[]) =>
  packages.map(({ artifact }) => artifact);

describe("the packages that a run of dev makes", () => {
  it("are those of the coming release and those of the beta, for every platform", () => {
    const made = packagesOfRun(
      { server: "0.15.0", desktop: "0.6.0" },
      { server: "0.15.0-beta.3", desktop: "0.6.0-beta.7" },
    );
    expect(names(made.server)).toEqual([
      "unreleased-image-0.15.0-amd64",
      "unreleased-image-0.15.0-arm64",
      "image-0.15.0-beta.3-amd64",
      "image-0.15.0-beta.3-arm64",
    ]);
    expect(names(made.desktop)).toEqual([
      "unreleased-desktop-0.6.0-Linux",
      "unreleased-desktop-0.6.0-Windows",
      "desktop-0.6.0-beta.7-Linux",
      "desktop-0.6.0-beta.7-Windows",
    ]);
  });

  it("are none of a line that is released, and no beta without a difference", () => {
    const made = packagesOfRun({ desktop: "0.6.0" }, {});
    expect(made.server).toEqual([]);
    expect(made.desktop).toEqual(packagesOf("desktop", "0.6.0", "stable"));
    expect(packagesOfRun({}, {})).toEqual({ server: [], desktop: [] });
  });
});
