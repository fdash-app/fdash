import { readFile } from "node:fs/promises";
import { fileURLToPath } from "node:url";
import { describe, expect, it } from "vitest";

interface Package {
  /** Of the workspace itself. */
  readonly isOwn: boolean;
  readonly needs: readonly string[];
}

/** The packages of a `Cargo.lock` by "name version"; a dependency there has its version only where two of a name are. */
function packages(lock: string): ReadonlyMap<string, Package> {
  const found = new Map<string, Package>();
  const versions = new Map<string, string>();
  for (const part of lock.split("[[package]]").slice(1)) {
    const [name, version] = ["name", "version"].map(
      (key) => new RegExp(`^${key} = "(.+)"`, "m").exec(part)?.[1],
    );
    if (name === undefined || version === undefined) throw new Error(`No package: ${part}`);
    const needs = /^dependencies = \[([^\]]*)\]/m.exec(part)?.[1] ?? "";
    versions.set(name, version);
    found.set(`${name} ${version}`, {
      isOwn: !/^source = /m.test(part),
      needs: [...needs.matchAll(/"([^"]+)"/g)].map(([, need]) => need ?? ""),
    });
  }
  const full = (need: string) => (need.includes(" ") ? need : `${need} ${versions.get(need) ?? ""}`);
  return new Map([...found].map(([id, { isOwn, needs }]) => [id, { isOwn, needs: needs.map(full) }]));
}

/** The crates of others that come with this one. */
function thirdParty(all: ReadonlyMap<string, Package>, name: string): ReadonlySet<string> {
  const seen = new Set([...all.keys()].filter((id) => id.startsWith(`${name} `)));
  for (const id of seen) for (const need of all.get(id)?.needs ?? []) seen.add(need);
  return new Set([...seen].filter((id) => all.get(id)?.isOwn === false));
}

describe("the licences of the text logic", () => {
  // THIRD-PARTY-LICENSES-RUST.md is made from the crates of the server alone (THIRD-PARTY-NOTICES.md).
  it.each(["fdash-text-web", "fdash-text-edit-web"])(
    "of %s are among those of the core, in the same versions",
    async (name) => {
      const lock = await readFile(
        fileURLToPath(new URL("../../../rust/Cargo.lock", import.meta.url)),
        "utf8",
      );
      const all = packages(lock);
      const [text, core] = [thirdParty(all, name), thirdParty(all, "fdash-server")];
      expect([...text].map((id) => id.split(" ")[0])).toEqual(
        expect.arrayContaining(["regress", "url", "idna"]),
      );
      expect([...text].filter((id) => !core.has(id))).toEqual([]);
    },
  );
});
