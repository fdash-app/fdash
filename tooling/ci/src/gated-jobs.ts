import type { Area } from "./areas.ts";

/** The runners of the parts, by the label that `runs-on` takes. */
export const RUNNERS = {
  linux: "ubuntu-latest",
  /** Not `latest`: the tools that package the desktop app change only on purpose (docs/releasing.md "Desktop line"). */
  "linux-desktop": "ubuntu-24.04",
  /** Free for public repositories; there is no `latest` label for it. */
  "linux-arm64": "ubuntu-24.04-arm",
  windows: "windows-latest",
} as const;
export type Runner = keyof typeof RUNNERS;

/** The jobs that build the core for the others in a debug build, with the plugins, by the runner of who takes them. */
const CORE_JOBS: Partial<Record<Runner, BuildJob>> = { linux: "core-linux", windows: "core-windows" };
/** The jobs that build the core as it ships. What is the same on every platform comes from `release-shared`. */
const RELEASE_JOBS: Record<Runner, BuildJob> = {
  linux: "release-linux-x64",
  "linux-desktop": "release-linux-x64",
  "linux-arm64": "release-linux-arm64",
  windows: "release-windows-x64",
};

/** Every job that builds for others. It runs when one of them does. */
export const BUILD_JOBS = [
  "core-linux",
  "core-windows",
  "release-shared",
  "release-linux-x64",
  "release-linux-arm64",
  "release-windows-x64",
] as const;
export type BuildJob = (typeof BUILD_JOBS)[number];

/** One entry of a job's matrix. It is left out when it passed before with the same content. */
export interface Part {
  /** Names its record; unique among all parts. */
  readonly id: string;
  /** What the run's page shows. */
  readonly name: string;
  readonly runner: Runner;
  /** What the steps of the job read as `matrix.<name>`. */
  readonly settings?: Readonly<Record<string, string>>;
  /** The files, and folders with "/" at their end, that it reads inside an area that its job ignores. */
  readonly reads?: readonly string[];
}

export interface GatedJob {
  /** What cannot change its result. Everything else counts, also what nobody thought of (`areas.ts`). */
  readonly ignores: readonly Area[];
  /** What it takes from the jobs that build: the debug build of the core, or the files of a release. */
  readonly takes: "nothing" | "core" | "release";
  /** It makes what a run of `dev` makes for good in the jobs `packages-*`, beside the verdict. */
  readonly makesPackages?: true;
  readonly parts: readonly Part[];
}

/** The jobs whose files a part takes. */
export function buildsFor({ takes }: Pick<GatedJob, "takes">, { runner }: Part): readonly BuildJob[] {
  if (takes === "nothing") return [];
  if (takes === "release") return ["release-shared", RELEASE_JOBS[runner]];
  const job = CORE_JOBS[runner];
  if (job === undefined) throw new Error(`No job builds the core for ${runner}`);
  return [job];
}

type Details = Pick<Part, "settings" | "reads">;
const linux = (id: string, name: string, settings?: Part["settings"], more?: Details): Part => ({
  id,
  name,
  runner: "linux",
  ...(settings && { settings }),
  ...more,
});
const windows = (...of: Parameters<typeof linux>): Part => ({ ...linux(...of), runner: "windows" });

/**
 * How many tests each shard of a project takes, so that all take equally long: Playwright cuts its list of tests into
 * pieces with these shares. They need not follow every new test, because a share only moves the cuts and each test is in
 * exactly one shard whatever the numbers are. How to measure them anew, and why there are not more shards:
 * docs/testing.md "Browser tests in CI".
 */
const E2E_SHARES = {
  "desktop-chromium": [91, 148, 136, 119, 135],
  "android-chromium": [101, 105, 53],
} as const;

/** What the process suite reads of the web app: it drives the built text logic through the calls of the app. */
export const TEXT_LOGIC_IN_APP = [
  "apps/web/package.json",
  "apps/web/tsconfig.json",
  "apps/web/src/i18n/said-in-texts.ts",
  ...[
    "logic-code.ts",
    "own-text-source.ts",
    "text-edit-logic.ts",
    "text-logic.process.test.ts",
    "text-logic.ts",
  ].map((name) => `apps/web/src/infrastructure/text-logic/${name}`),
];
const PROCESS_SUITE = [{ suite: "process" }, { reads: TEXT_LOGIC_IN_APP }] as const;

/** What tests an unpacked app. */
const PACKAGED_APP = { reads: ["e2e/electron/", "e2e/fixtures/", "playwright.electron.config.ts"] } as const;

/** The jobs of `ci.yml` that a run may skip, by their id. */
const GATED_JOBS = {
  // Its tests start the built main process of the desktop app, hence not `desktop`.
  rust: {
    ignores: ["docs", "web", "browserTests", "conformance"],
    takes: "nothing",
    parts: [
      linux("rust-lints-linux", "lints, Linux", { part: "lints" }),
      linux("rust-tests-linux", "tests, Linux", { part: "tests" }),
      windows("rust-lints-windows", "lints, Windows", { part: "lints" }),
      windows("rust-tests-windows", "tests, Windows", { part: "tests" }),
    ],
  },
  "rust-timing": {
    ignores: ["docs", "web", "browserTests", "conformance"],
    takes: "nothing",
    parts: [linux("rust-timing", "Linux")],
  },
  "rust-plugins": {
    ignores: ["docs", "web", "browserTests", "desktop", "conformance"],
    takes: "core",
    parts: [linux("rust-plugins", "Linux")],
  },
  // With the process suite, which bundles the desktop app too.
  conformance: {
    ignores: ["docs", "web", "browserTests"],
    takes: "core",
    parts: [
      linux("conformance-linux", "Linux", ...PROCESS_SUITE),
      linux("conformance-oldest-node", "oldest Node", { node: "oldest" }),
      windows("conformance-windows", "Windows", ...PROCESS_SUITE),
    ],
  },
  faults: {
    ignores: ["docs", "web", "browserTests", "desktop"],
    takes: "core",
    parts: [linux("faults-linux", "Linux"), windows("faults-windows", "Windows")],
  },
  startup: {
    ignores: ["docs", "browserTests", "desktop", "conformance"],
    takes: "release",
    parts: [linux("startup", "Linux")],
  },
  e2e: {
    ignores: ["docs", "desktop", "conformance"],
    takes: "core",
    parts: Object.entries(E2E_SHARES).flatMap(([project, shares]) =>
      shares.map((_, index) => {
        const shard = `${index + 1}/${shares.length}`;
        const settings = { project, shard, shares: shares.join(":") };
        return linux(`e2e-${project}-${index + 1}`, `${project} ${shard}`, settings);
      }),
    ),
  },
  desktop: {
    ignores: ["docs", "conformance"],
    takes: "core",
    parts: [windows("desktop-windows", "Windows")],
  },
  // What it alone checks is how the image is put together. Its build context has all of `apps` and `tooling`, but of the
  // desktop app and the conformance suite it reads only the manifests, which every installation checks, and the code of the web
  // app goes through Vite as in the browser tests. How the web app is built counts.
  docker: {
    ignores: ["docs", "browserTests", "webSources", "desktop", "conformance"],
    takes: "release",
    makesPackages: true,
    parts: [
      linux("docker", "amd64", { arch: "amd64" }),
      { ...linux("docker-arm64", "arm64", { arch: "arm64" }), runner: "linux-arm64" },
    ],
  },
  // What it alone checks is how the packages are put together, and that the unpacked app starts. The job `desktop` runs the
  // same tests on the sources of the app, so of the web app only how it is built counts, and of the browser tests only those of
  // Electron. The conformance suite is not ignored: one of its cases runs here.
  "desktop-package": {
    ignores: ["docs", "webSources", "browserTests"],
    takes: "release",
    makesPackages: true,
    parts: [
      {
        ...linux("desktop-package-linux", "Linux", undefined, PACKAGED_APP),
        runner: "linux-desktop",
      },
      windows("desktop-package-windows", "Windows", undefined, PACKAGED_APP),
    ],
  },
} as const satisfies Record<string, GatedJob>;

type GatedJobId = keyof typeof GATED_JOBS;

export const gatedJobs = Object.entries(GATED_JOBS) as readonly (readonly [GatedJobId, GatedJob])[];

/** The jobs that run whatever changed: they are quick, or their answer changes without a change of the content. */
export const CONSTANT_JOBS = ["plan", "images", "static", "types", "test", "windows", "crates"] as const;

/**
 * What cannot change the executables of the core and the components of the plugins. The conformance suite counts,
 * because it says how the worker with bad disks is built.
 */
export const CORE_IGNORES = ["docs", "web", "browserTests", "desktop"] as const satisfies readonly Area[];
