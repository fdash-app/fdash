import { createHash } from "node:crypto";
import { describe, expect, it } from "vitest";
import { builtFiles, missingFiles } from "./built-files.ts";
import { type BuildSources, takeBuild } from "./take-build.ts";

const OURS = { name: "fdash-app/fdash", id: 7 };
const WANTED = { name: "release-core-Linux-X64", key: "release-core-Linux-X64-abc" };
const EXECUTABLE = "rust/target/ship/release/fdash-server";
const ZIP = new TextEncoder().encode("a zip");
const DIGEST = `sha256:${createHash("sha256").update(ZIP).digest("hex")}`;

const artifact = (name: string, run: number, more: object = {}, from: object = {}) => ({
  id: run * 10,
  name,
  expired: false,
  digest: DIGEST,
  ...more,
  workflow_run: { id: run, repository_id: 7, head_repository_id: 7, ...from },
});
const run = (more: object = {}) => ({
  event: "push",
  path: ".github/workflows/ci.yml",
  head_repository: { full_name: OURS.name },
  ...more,
});

interface World {
  readonly pointers?: readonly object[];
  readonly run?: object;
  readonly file?: object;
  readonly listing?: readonly string[];
  readonly down?: boolean;
}

/** GitHub with one run, 1, that offers the build. */
async function take(world: World) {
  const kept: string[] = [];
  const said: string[] = [];
  const sources: BuildSources = {
    async get(path) {
      if (world.down) throw new Error("GitHub answered 502");
      if (path.startsWith("actions/artifacts?"))
        return { artifacts: world.pointers ?? [artifact(`built-${WANTED.key}`, 1)] };
      if (/^actions\/runs\/\d+$/.test(path)) return world.run ?? run();
      const id = Number(/^actions\/runs\/(\d+)\//.exec(path)?.[1]);
      return { artifacts: [{ ...artifact(WANTED.name, id), ...world.file }] };
    },
    download: async () => ZIP,
    unpack: async (_, archive) => ({
      listing: world.listing ?? ["rust/", EXECUTABLE],
      keep: async () => {
        kept.push(archive);
      },
    }),
  };
  const from = await takeBuild(WANTED, OURS, sources, (line) => said.push(line));
  return { from, kept, said: said.join("\n") };
}

describe("takeBuild", () => {
  it("takes what a push run of this repository built", async () => {
    expect(await take({})).toMatchObject({ from: 1, kept: ["core.tar"] });
    expect(await take({ run: run({ event: "workflow_dispatch" }) })).toMatchObject({ from: 1 });
  });

  it.each([
    ["no run offers it", { pointers: [] }],
    ["the offer is of another name", { pointers: [artifact("built-other", 1)] }],
    ["the offer has expired", { pointers: [artifact(`built-${WANTED.key}`, 1, { expired: true })] }],
    [
      "the offer is of a fork",
      { pointers: [artifact(`built-${WANTED.key}`, 1, {}, { head_repository_id: 8 })] },
    ],
    ["the run is of a pull request", { run: run({ event: "pull_request" }) }],
    ["the run is of another kind", { run: run({ event: "pull_request_target" }) }],
    [
      "the run has another repository as its head",
      { run: run({ head_repository: { full_name: "x/fdash" } }) },
    ],
    ["the run is of another workflow", { run: run({ path: ".github/workflows/other.yml" }) }],
    ["the files have expired", { file: { expired: true } }],
    ["GitHub gives no digest", { file: { digest: null } }],
    ["the download differs from the digest", { file: { digest: "sha256:00" } }],
    ["the archive lacks a file", { listing: ["rust/"] }],
    ["GitHub does not answer", { down: true }],
    ["the answer is odd", { run: { event: "push" } }],
  ] as const)("compiles when %s", async (_, world) => {
    expect(await take(world)).toMatchObject({ from: undefined, kept: [] });
  });

  it("goes on to the next run that offers it", async () => {
    const pointers = [2, 1].map((id) => artifact(`built-${WANTED.key}`, id));
    const answers = await take({ pointers, file: { digest: "sha256:00" } });
    expect(answers.said).toContain("Not from run 2");
    expect(answers.said).toContain("Not from run 1");
  });

  it("warns when there is nothing to ask", async () => {
    expect((await take({ down: true })).said).toContain("::warning::");
  });
});

describe("the files of a build", () => {
  it("takes a folder only with a file in it, and names with or without ./", () => {
    const shared = builtFiles("release-shared");
    const complete = shared.files.map((file) => (file.endsWith("/") ? `./${file}a` : `./${file}`));
    expect(missingFiles(shared, complete)).toEqual([]);
    expect(missingFiles(shared, [...shared.files])).toEqual(
      shared.files.filter((file) => file.endsWith("/")),
    );
  });

  it("knows no other names", () => {
    expect(() => builtFiles("release-core-Linux-X86")).toThrow("Nobody says");
  });
});
