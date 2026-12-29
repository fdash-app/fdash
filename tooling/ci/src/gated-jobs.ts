import type { Area } from "./areas.ts";

export type System = "Linux" | "Windows";

/** One entry of a job's matrix. It is left out when it passed before with the same content. */
export interface Part {
  /** Names its record; unique among all parts. */
  readonly id: string;
  /** What the run's page shows. */
  readonly name: string;
  readonly system: System;
  /** What the steps of the job read as `matrix.<name>`. */
  readonly settings?: Readonly<Record<string, string>>;
  /** The files it reads inside an area that its job ignores. */
  readonly reads?: readonly string[];
}

export interface GatedJob {
  /** What cannot change its result. Everything else counts, also what nobody thought of (`areas.ts`). */
  readonly ignores: readonly Area[];
  /** Whether it takes the core and the plugins in Rust from the jobs `core-linux` and `core-windows`. */
  readonly usesCore: boolean;
  readonly parts: readonly Part[];
}

type Details = Pick<Part, "settings" | "reads">;
const linux = (id: string, name: string, settings?: Part["settings"], more?: Details): Part => ({
  id,
  name,
  system: "Linux",
  ...(settings && { settings }),
  ...more,
});
const windows = (...of: Parameters<typeof linux>): Part => ({ ...linux(...of), system: "Windows" });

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
  ...["own-text-source.ts", "text-logic.process.test.ts", "text-logic.ts"].map(
    (name) => `apps/web/src/infrastructure/text-logic/${name}`,
  ),
];
const PROCESS_SUITE = [{ suite: "process" }, { reads: TEXT_LOGIC_IN_APP }] as const;

/** The jobs of `ci.yml` that a run may skip, by their id. */
const GATED_JOBS = {
  // Its tests start the built main process of the desktop app, hence not `desktop`.
  rust: {
    ignores: ["docs", "web", "browserTests", "conformance"],
    usesCore: false,
    parts: [
      linux("rust-lints-linux", "lints, Linux", { part: "lints" }),
      linux("rust-tests-linux", "tests, Linux", { part: "tests" }),
      windows("rust-lints-windows", "lints, Windows", { part: "lints" }),
      windows("rust-tests-windows", "tests, Windows", { part: "tests" }),
    ],
  },
  "rust-timing": {
    ignores: ["docs", "web", "browserTests", "conformance"],
    usesCore: false,
    parts: [linux("rust-timing", "Linux")],
  },
  "rust-plugins": {
    ignores: ["docs", "web", "browserTests", "desktop", "conformance"],
    usesCore: true,
    parts: [linux("rust-plugins", "Linux")],
  },
  // With the process suite, which bundles the desktop app too.
  conformance: {
    ignores: ["docs", "web", "browserTests"],
    usesCore: true,
    parts: [
      linux("conformance-linux", "Linux", ...PROCESS_SUITE),
      linux("conformance-oldest-node", "oldest Node", { node: "oldest" }),
      windows("conformance-windows", "Windows", ...PROCESS_SUITE),
    ],
  },
  faults: {
    ignores: ["docs", "web", "browserTests", "desktop"],
    usesCore: true,
    parts: [linux("faults-linux", "Linux"), windows("faults-windows", "Windows")],
  },
  startup: {
    ignores: ["docs", "browserTests", "desktop", "conformance"],
    usesCore: false,
    parts: [linux("startup", "Linux")],
  },
  e2e: {
    ignores: ["docs", "desktop", "conformance"],
    usesCore: true,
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
    usesCore: true,
    parts: [windows("desktop-windows", "Windows")],
  },
  // What it alone checks is how the image is put together. Its build context has all of `apps` and `tooling`, but of the
  // desktop app and the conformance suite it reads only the manifests, which every installation checks, and the code of the web
  // app goes through Vite as in the browser tests. How the web app is built counts.
  docker: {
    ignores: ["docs", "browserTests", "webSources", "desktop", "conformance"],
    usesCore: false,
    parts: [linux("docker", "Linux")],
  },
} as const satisfies Record<string, GatedJob>;

type GatedJobId = keyof typeof GATED_JOBS;

export const gatedJobs = Object.entries(GATED_JOBS) as readonly (readonly [GatedJobId, GatedJob])[];

/** The jobs that build the core for the others, by the system. */
export const CORE_JOBS = { Linux: "core-linux", Windows: "core-windows" } as const satisfies Record<
  System,
  string
>;

/** The jobs that run whatever changed: they are quick, or their answer changes without a change of the content. */
export const CONSTANT_JOBS = [
  "plan",
  "windows-image",
  "static",
  "types",
  "test",
  "windows",
  "crates",
] as const;

/**
 * What cannot change the executables of the core and the components of the plugins. The conformance suite counts,
 * because it says how the worker with bad disks is built.
 */
export const CORE_IGNORES = ["docs", "web", "browserTests", "desktop"] as const satisfies readonly Area[];
