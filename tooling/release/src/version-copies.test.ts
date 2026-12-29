import { expect, it } from "vitest";
import { packagedVersions, readRepositoryFile } from "./repository.ts";
import { COPIES, withVersions } from "./version-copies.ts";

const versions = { server: "0.15.0", desktop: "0.6.0" };

it("writes the versions wherever somebody is told which one to take", () => {
  const before = [
    "**fdash 0.14.1** and **fdash desktop 0.5.0**, from the release `desktop-v0.5.0`",
    "| `damson/fdash` | `0.14.1`, `0.14`, `latest` |",
    "Pin `damson/fdash:0.14` or `ghcr.io/fdash-app/fdash:0.14.1`, `caddy:2.11`.",
    "docker build --build-arg FDASH_VERSION=0.14.1 -t fdash:0.14.1 .",
  ].join("\n");
  const after = [
    "**fdash 0.15.0** and **fdash desktop 0.6.0**, from the release `desktop-v0.6.0`",
    "| `damson/fdash` | `0.15.0`, `0.15`, `latest` |",
    "Pin `damson/fdash:0.15` or `ghcr.io/fdash-app/fdash:0.15.0`, `caddy:2.11`.",
    "docker build --build-arg FDASH_VERSION=0.15.0 -t fdash:0.15.0 .",
  ].join("\n");
  expect(withVersions(before, versions)).toBe(after);
  expect(withVersions(after, versions)).toBe(after);
});

it("leaves the example of a beta alone", () => {
  const beta = "`ghcr.io/fdash-app/fdash:0.15.0-beta.3` or `ghcr.io/fdash-app/fdash:dev`";
  expect(withVersions(beta, versions)).toBe(beta);
});

it.each(COPIES)("%s names the versions of the repository", async (file) => {
  const text = await readRepositoryFile(file);
  expect(withVersions(text, await packagedVersions("stable"))).toBe(text);
  expect(withVersions(text, { server: "9.8.7", desktop: "9.8.7" })).not.toBe(text);
});
