import { readdirSync, readFileSync } from "node:fs";
import { join } from "node:path";
import { fileURLToPath } from "node:url";
import { describe, expect, it } from "vitest";

/**
 * One Rust for the core, the plugins, CI and the images: a file of rustup names it where people build the plugins, but
 * a workflow and a Dockerfile have to name it themselves.
 */
const repo = fileURLToPath(new URL("../../../", import.meta.url));
const WORKFLOWS = ".github/workflows";
const NAMED = /\b(?:RUSTUP_TOOLCHAIN[:=] ?|rust:)(\d+\.\d+\.\d+)/g;

const read = (path: string) => readFileSync(join(repo, path), "utf8");
const channelOf = (path: string) => /^channel = "(\d+\.\d+\.\d+)"$/m.exec(read(path))?.[1];
const pinned = channelOf("plugins/rust-toolchain.toml");

describe("the Rust toolchain", () => {
  const files = [
    "Dockerfile",
    "tooling/bench/Dockerfile",
    ...readdirSync(join(repo, WORKFLOWS)).map((name) => `${WORKFLOWS}/${name}`),
  ];
  const places = files.flatMap((file) =>
    [...read(file).matchAll(NAMED)].map(([, version]) => ({ file, version })),
  );

  it("has the version of plugins/rust-toolchain.toml everywhere", () => {
    expect(pinned).toBeDefined();
    expect(places.filter(({ version }) => version !== pinned)).toEqual([]);
    expect(new Set(places.map(({ file }) => file))).toEqual(
      new Set([
        "Dockerfile",
        "tooling/bench/Dockerfile",
        ...["advisories", "ci", "release"].map((name) => `${WORKFLOWS}/${name}.yml`),
      ]),
    );
  });

  it("is the same for the native app and the text logic of the web app", () => {
    expect(channelOf("apps/desktop-native/rust-toolchain.toml")).toBe(pinned);
  });

  it("is new enough for the core", () => {
    const oldest = /^rust-version = "([\d.]+)"$/m.exec(read("rust/Cargo.toml"))?.[1];
    expect(`${String(pinned)}.`.startsWith(`${String(oldest)}.`)).toBe(true);
  });
});
