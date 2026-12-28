/**
 * The test suites, by what a test needs (docs/testing.md "Test suites"). Every test file belongs to
 * exactly one suite (`test-suites.test.ts` fails otherwise), so a new file can never silently stop
 * running. Tests that start long-lived processes (workers, plugin hosts) belong to the process
 * suite; a test may run a short command that ends within the call (`execFileSync("mkfifo", ...)`)
 * only in the node or process suite. CI runs each suite in its own job; `vitest.config.ts` turns them into Vitest projects.
 */
export interface TestSuite {
  readonly name: "unit" | "repository" | "web" | "node" | "process";
  readonly description: string;
  readonly include: readonly string[];
  readonly exclude: readonly string[];
  /**
   * Whether every test file gets fresh modules and a fresh environment. Without it, the files of
   * one Vitest worker share them, which saves most of the import and DOM setup time;
   * `shared-environment-guard.ts` then makes sure a file leaves nothing behind.
   */
  readonly isolate: boolean;
  /** How long a test may take, in milliseconds. */
  readonly testTimeout: number;
  /** Setup files besides the guard. */
  readonly setupFiles?: readonly string[];
}

/** For what stays in one process and computes. */
const IN_PROCESS_MS = 5_000;
/** For reading all files of the repository, generating everything from them, or starting a program: slow on a busy machine. */
const REPOSITORY_OR_PROGRAM_MS = 60_000;

const COMMON_EXCLUDE = ["**/node_modules/**", "**/dist/**", "**/*.perf.test.{ts,tsx}"] as const;

/**
 * Timing tests (`*.perf.test.ts`) run apart from every suite, one file at a time
 * (`vitest.perf.config.ts`, which takes these globs). Every perf file must match one of them.
 */
export const PERF_INCLUDE = [
  "{apps,packages,plugins}/*/src/**/*.perf.test.{ts,tsx}",
  "tooling/*/src/**/*.perf.test.ts",
] as const;
const PROCESS_TESTS = "**/*.process.test.{ts,tsx}";

export const TEST_SUITES: readonly TestSuite[] = [
  {
    name: "unit",
    description: "Pure logic: no disk, network, processes or DOM (contracts, web-core, plugin-sdk)",
    include: ["packages/{contracts,web-core,plugin-sdk}/src/**/*.test.{ts,tsx}"],
    exclude: [...COMMON_EXCLUDE, PROCESS_TESTS],
    isolate: false,
    testTimeout: IN_PROCESS_MS,
  },
  {
    name: "repository",
    description: "The rules of the repository and its tools, many of which read all its files",
    include: ["tooling/*/src/**/*.test.ts"],
    exclude: [...COMMON_EXCLUDE, PROCESS_TESTS],
    isolate: false,
    testTimeout: REPOSITORY_OR_PROGRAM_MS,
  },
  {
    name: "web",
    description: "React UI and browser adapters in a simulated DOM (apps/web, ui-kit)",
    include: ["{apps/web,packages/ui-kit}/src/**/*.test.{ts,tsx}"],
    exclude: [...COMMON_EXCLUDE, PROCESS_TESTS],
    isolate: false,
    testTimeout: IN_PROCESS_MS,
    setupFiles: ["./apps/web/src/test-support/abandoned-test.ts"],
  },
  {
    name: "node",
    description:
      "The plugin host, the desktop app's main process and the plugins in one process, with real temp folders",
    include: [
      "apps/{plugin-host,desktop}/src/**/*.test.{ts,tsx}",
      "plugins/*/src/**/*.test.{ts,tsx}",
      "templates/plugin/src/**/*.test.ts",
    ],
    exclude: [...COMMON_EXCLUDE, PROCESS_TESTS],
    isolate: false,
    testTimeout: IN_PROCESS_MS,
  },
  {
    name: "process",
    description: "Real plugin processes and programs (needs `tsc -b` first)",
    include: [`{apps,packages,plugins}/*/src/${PROCESS_TESTS}`, `tooling/*/src/${PROCESS_TESTS}`],
    exclude: [...COMMON_EXCLUDE],
    // Few files, each bound by the processes it starts: sharing would save little.
    isolate: true,
    testTimeout: REPOSITORY_OR_PROGRAM_MS,
  },
];
