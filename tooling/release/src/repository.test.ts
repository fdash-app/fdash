import { execFile } from "node:child_process";
import { mkdir, mkdtemp, readdir, readFile, rm, writeFile } from "node:fs/promises";
import { tmpdir } from "node:os";
import { dirname, join } from "node:path";
import { promisify } from "node:util";
import { API_VERSION, pluginRuntime } from "@fdash-app/contracts";
import { afterEach, describe, expect, it, vi } from "vitest";
import { withoutRepository } from "./own-repository.ts";
import { parseReleaseTag, parseVersion } from "./release-tag.ts";
import {
  apiVersionIn,
  readApiVersion,
  readFingerprintRelease,
  readKeptComponents,
  readPackageVersion,
  readPluginApiVersion,
  readRepositoryFile,
  writePackageVersion,
} from "./repository.ts";

afterEach(() => vi.unstubAllEnvs());

/** Git in a folder, whatever repository a hook or `git rebase --exec` around these tests names. */
const gitIn = (cwd: string) => {
  const env = withoutRepository(process.env);
  return (...args: string[]) => promisify(execFile)("git", args, { cwd, env });
};

/** Makes a repository in `root` with a kept component and kept screens: their hashes, and the tree that holds them. */
async function makeRepository(root: string) {
  const git = gitIn(root);
  const file = "packages/contracts/api/plugin/0.6/0.6.0.wasm";
  await mkdir(dirname(join(root, file)), { recursive: true });
  await writeFile(join(root, file), "component");
  await writeFile(join(root, file.replace(/wasm$/, "json")), "{}");
  const screens = file.replace(/wasm$/, "js");
  await writeFile(join(root, screens), "screens");
  await git("init", "--quiet");
  await git("add", ".");
  const tree = (await git("write-tree")).stdout.trim();
  const hashOf = async (name: string) => (await git("hash-object", name)).stdout.trim();
  return { tree, kept: { [file]: await hashOf(file), [screens]: await hashOf(screens) } };
}

describe("release sources", () => {
  it("reads the API version the contracts declare", async () => {
    expect(await readApiVersion()).toBe(API_VERSION);
    expect(apiVersionIn('export const API_VERSION = "1.2.3";\n')).toBe("1.2.3");
  });

  it("finds the fingerprint of the version of each API", async () => {
    const version = await readPluginApiVersion();
    expect(version).toBe(pluginRuntime.PLUGIN_API_VERSION);
    const releases = [
      await readFingerprintRelease("plugin", version),
      await readFingerprintRelease("http", API_VERSION),
    ];
    for (const release of releases) if (release !== null) expect(parseReleaseTag(release)).toBeDefined();
    await expect(readFingerprintRelease("http", "0.0.1")).rejects.toThrow("0.0.1.json");
  });

  it("lists the components kept at a commit by the hash of git", async () => {
    const root = await mkdtemp(join(tmpdir(), "fdash-release-"));
    try {
      const { tree, kept } = await makeRepository(root);
      expect(await readKeptComponents(tree, root)).toEqual(kept);
    } finally {
      await rm(root, { recursive: true, force: true });
    }
  });

  it("leaves the repository alone that the variables of git name, as in a hook or a rebase", async () => {
    const root = await mkdtemp(join(tmpdir(), "fdash-release-"));
    try {
      const [named, own] = [join(root, "named"), join(root, "own")];
      await mkdir(named);
      await mkdir(own);
      await gitIn(named)("init", "--quiet");
      const dir = join(named, ".git");
      const before = [await readFile(join(dir, "config"), "utf8"), await readdir(dir)];
      vi.stubEnv("GIT_DIR", dir);
      vi.stubEnv("GIT_COMMON_DIR", dir);
      vi.stubEnv("GIT_INDEX_FILE", join(dir, "index"));
      vi.stubEnv("GIT_WORK_TREE", named);
      vi.stubEnv("GIT_OBJECT_DIRECTORY", join(dir, "objects"));

      const { tree, kept } = await makeRepository(own);

      expect(await readKeptComponents(tree, own)).toEqual(kept);
      expect([await readFile(join(dir, "config"), "utf8"), await readdir(dir)]).toEqual(before);
    } finally {
      await rm(root, { recursive: true, force: true });
    }
  });

  it("knows every variable that git itself counts as one of a repository", async () => {
    const { stdout } = await promisify(execFile)("git", ["rev-parse", "--local-env-vars"]);
    const names = [
      ...stdout.split(/\r?\n/).filter((name) => name !== ""),
      "GIT_CONFIG_KEY_0",
      "GIT_CONFIG_VALUE_0",
    ];
    expect(names).toContain("GIT_DIR");
    const env = Object.fromEntries([...names, "GIT_EDITOR", "PATH"].map((name) => [name, "x"]));
    expect(withoutRepository(env)).toEqual({ GIT_EDITOR: "x", PATH: "x" });
  });

  it("sets the version of a package and nothing else in its file", async () => {
    const root = await mkdtemp(join(tmpdir(), "fdash-release-"));
    try {
      const text = '{\n  "name": "x",\n  "version": "0.9.0",\n  "tools": { "y": "0.9.0" }\n}\n';
      await writeFile(join(root, "package.json"), text);
      await writePackageVersion("0.10.0", "package.json", root);
      expect(await readRepositoryFile("package.json", root)).toBe(
        text.replace('"version": "0.9.0"', '"version": "0.10.0"'),
      );
    } finally {
      await rm(root, { recursive: true, force: true });
    }
  });

  it("keeps the release version in package.json a semantic version a tag can name", async () => {
    expect(parseVersion(await readPackageVersion())).toBeDefined();
  });
});
