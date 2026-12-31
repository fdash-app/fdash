/**
 * The rules of the Rust workspace that need no compiler (docs/progress/rust-plan.md, sections 2 and
 * 7, and for modules ADR-0056): who may depend on what, where versions and lints stand, how long a file may be. They read the
 * manifests and sources as text, so they run in the unit suite without Rust.
 */

interface CrateRule {
  /** The folder in `rust/crates/`, or `modules/<name>` or `shared/<name>`. */
  readonly folder: string;
  readonly workspace: readonly string[];
  readonly thirdParty: readonly string[];
  readonly development: readonly string[];
}

const crate = (folder: string, rule: Partial<Omit<CrateRule, "folder">>): CrateRule => ({
  folder,
  workspace: [],
  thirdParty: [],
  development: [],
  ...rule,
});

/** Allowed dependencies. Changing a line here is changing the plan: give the reason there. */
export const RUST_CRATES: readonly CrateRule[] = [
  crate("json", { thirdParty: ["ryu-js"] }),
  crate("domain", {
    workspace: ["json"],
    thirdParty: ["thiserror", "unicode-normalization"],
    development: ["proptest"],
  }),
  crate("encodings", { thirdParty: ["encoding_rs"], development: ["proptest"] }),
  // Outside `shared/` as the core uses it; logic in `shared/` may, too (ADR-0061, decision 9).
  crate("file-changes", { thirdParty: ["sha2", "thiserror"], development: ["proptest"] }),
  crate("contracts", { workspace: ["json"], thirdParty: ["regress", "url"] }),
  crate("application", {
    workspace: ["domain", "encodings", "file-changes", "json"],
    thirdParty: ["async-trait", "bytes", "futures-util", "tokio"],
    // Itself: its integration tests use the fakes of its feature `testing`.
    development: ["fdash-application", "proptest"],
  }),
  crate("core-api", {
    workspace: ["application", "contracts", "domain", "encodings", "file-changes", "json"],
    thirdParty: ["base64", "bytes", "futures-util", "serde_json", "sha2", "tokio"],
  }),
  crate("os", {
    thirdParty: ["hmac", "libc", "rustix", "sha2", "wasmtime", "windows-sys"],
    development: ["tempfile"],
  }),
  // The clipboard helper of the desktop app (ADR-0063), a process of its own; nothing depends on it.
  crate("clipboard", { workspace: ["contracts", "domain", "json", "os"] }),
  crate("adapters", {
    workspace: ["application", "contracts", "core-api", "domain", "encodings", "file-changes", "json", "os"],
    thirdParty: [
      "async-trait",
      "base64",
      "bytes",
      "flate2",
      "futures-util",
      "getrandom",
      "hmac",
      "rusqlite",
      "rustls",
      "semver",
      "sha2",
      "tokio",
      "toml",
      "unicode-normalization",
      "ureq",
      "uuid",
      "wasmparser",
    ],
    development: ["tempfile"],
  }),
  crate("job-runtime", {
    workspace: ["adapters", "application", "contracts", "core-api", "domain", "encodings", "json", "os"],
    thirdParty: ["memchr", "sha2"],
    // `proptest`: any edit of a file, cut off anywhere. `tokio`: a retry is the server's, and its roots do
    // their file calls on tokio's threads.
    development: ["proptest", "tempfile", "tokio"],
  }),
  crate("wasm-host", {
    workspace: ["application", "contracts", "json", "os"],
    thirdParty: ["bytes", "futures-util", "tokio", "wasmtime"],
  }),
  crate("server", {
    workspace: [
      "adapters",
      "application",
      "contracts",
      "core-api",
      "domain",
      "job-runtime",
      "json",
      "os",
      "wasm-host",
    ],
    thirdParty: [
      "axum",
      "flate2",
      "futures-util",
      "httpdate",
      "hyper",
      "hyper-util",
      "percent-encoding",
      "tokio",
      "url",
    ],
    development: ["tempfile"],
  }),
];

/**
 * The features that can be removed (ADR-0056), by folder in `rust/modules/`: one line each, with the third-party crates
 * it uses. Only the server depends on them, and they never depend on each other.
 */
export const RUST_MODULES: Readonly<Record<string, readonly string[]>> = {
  "plugin-repositories": ["async-trait", "bytes", "futures-util", "sha2", "tokio", "ureq"],
  undo: ["futures-util", "sha2"],
};

/**
 * The logic that clients of the core run (ADR-0058), by folder in `rust/shared/`, with the crates of the workspace each may
 * use. No part of the core: no crate of the core depends on them. They name no third-party crate of their own, as every byte
 * of them goes to the browser; those of `fdash-contracts` and `fdash-file-changes` come with it.
 */
export const RUST_SHARED: Readonly<Record<string, Partial<Omit<CrateRule, "folder">>>> = {
  "text-edit": {
    workspace: ["file-changes", "text-model"],
    development: ["fdash-encodings", "fdash-json", "proptest"],
  },
  "text-edit-web": {
    workspace: ["contracts", "file-changes", "text-edit", "text-model"],
  },
  // Its tests compare what is text with the core.
  "text-model": { workspace: ["contracts"], development: ["fdash-domain", "fdash-encodings"] },
  "text-web": { workspace: ["contracts", "text-model"] },
};

const moduleRule = (name: string, thirdParty: readonly string[]): CrateRule =>
  crate(`modules/${name}`, {
    workspace: ["adapters", "application", "contracts", "core-api", "domain", "json", "os"],
    thirdParty,
    development: ["fdash-job-runtime", "proptest", "tempfile"],
  });

function ruleOf(folder: string): CrateRule | undefined {
  const module = /^modules\/(.+)$/.exec(folder)?.[1];
  if (module !== undefined) {
    const thirdParty = RUST_MODULES[module];
    return thirdParty && moduleRule(module, thirdParty);
  }
  const shared = /^shared\/(.+)$/.exec(folder)?.[1];
  if (shared !== undefined) {
    const uses = RUST_SHARED[shared];
    return uses && crate(folder, uses);
  }
  const rule = RUST_CRATES.find((entry) => entry.folder === folder);
  if (folder !== "server" || rule === undefined) return rule;
  return { ...rule, workspace: [...rule.workspace, ...Object.keys(RUST_MODULES)] };
}

/**
 * The crates that repeat the lint table: `os`, the one that may hold `unsafe` code (ADR-0040, 6), and those whose
 * functions a browser calls, as `#[unsafe(no_mangle)]` counts as such.
 */
const UNSAFE_CRATES = ["os", "shared/text-edit-web", "shared/text-web"];
/** Crates under Apache-2.0: `contracts` as `packages/contracts`, and what it needs (ADR-0030). */
const APACHE_CRATES = ["contracts", "json"];
const MAX_LINES = 300;
const EM_DASH = "\u2014";

/** The lines of a TOML file by section name, without comments and blank lines. */
function tomlSections(text: string): ReadonlyMap<string, readonly string[]> {
  const sections = new Map<string, string[]>();
  let current: string[] = [];
  for (const line of text.split("\n").map((raw) => raw.trim())) {
    const header = /^\[(.+)\]$/.exec(line)?.[1];
    if (header !== undefined) {
      current = sections.get(header) ?? [];
      sections.set(header, current);
    } else if (line !== "" && !line.startsWith("#")) {
      current.push(line);
    }
  }
  return sections;
}

interface Dependency {
  readonly name: string;
  readonly inherited: boolean;
}

/** The dependencies of a manifest, of every platform. */
function dependencies(manifest: string, kind: "dependencies" | "dev-dependencies"): Dependency[] {
  return [...tomlSections(manifest)]
    .filter(([section]) => section === kind || section.endsWith(`.${kind}`))
    .flatMap(([, lines]) => lines)
    .map((line) => ({
      name: /^[\w-]+/.exec(line)?.[0] ?? line,
      inherited: /^[\w-]+(\.workspace = true$| = \{ workspace = true\b)/.test(line),
    }));
}

/** What a crate's manifest breaks; `workspace` is the text of `rust/Cargo.toml`. */
export function manifestViolations(folder: string, manifest: string, workspace: string): string[] {
  const rule = ruleOf(folder);
  if (rule === undefined) return [`${folder}: not in RUST_CRATES, RUST_MODULES or RUST_SHARED`];
  const allowed = [...rule.workspace.map((name) => `fdash-${name}`), ...rule.thirdParty];
  const production = dependencies(manifest, "dependencies");
  const development = dependencies(manifest, "dev-dependencies");
  return [
    ...production.filter((dep) => !allowed.includes(dep.name)).map((dep) => `${folder} uses ${dep.name}`),
    ...development
      .filter((dep) => ![...allowed, ...rule.development].includes(dep.name))
      .map((dep) => `${folder} uses ${dep.name} in tests`),
    ...[...production, ...development]
      .filter((dep) => !dep.inherited)
      .map((dep) => `${folder}: ${dep.name} has its own version (use workspace = true)`),
    ...lintViolations(folder, manifest, workspace),
    ...licenceViolations(folder, manifest),
  ];
}

function licenceViolations(folder: string, manifest: string): string[] {
  const expected = APACHE_CRATES.includes(folder) ? 'license = "Apache-2.0"' : "license.workspace = true";
  return tomlSections(manifest).get("package")?.includes(expected) === true
    ? []
    : [`${folder}: expected ${expected}`];
}

function lintViolations(folder: string, manifest: string, workspace: string): string[] {
  const own = tomlSections(manifest);
  if (!UNSAFE_CRATES.includes(folder)) {
    return own.get("lints")?.join() === "workspace = true" ? [] : [`${folder}: takes no workspace lints`];
  }
  const shared = tomlSections(workspace);
  return ["rust", "clippy", "cargo"].flatMap((tool) => {
    const expected = (shared.get(`workspace.lints.${tool}`) ?? []).map((line) =>
      line === 'unsafe_code = "forbid"' ? 'unsafe_code = "allow"' : line,
    );
    return expected.length > 0 && expected.join("\n") === own.get(`lints.${tool}`)?.join("\n")
      ? []
      : [`${folder}: lints.${tool} differs from the workspace`];
  });
}

/** Lines of code: without blank lines, comments and `#[cfg(test)]` modules (rustfmt's layout). */
export function rustCodeLines(source: string): number {
  let count = 0;
  let inTests = false;
  let inComment = false;
  const lines = source.split("\n");
  for (const [index, raw] of lines.entries()) {
    const line = raw.trim();
    if (inTests) {
      inTests = raw !== "}";
      continue;
    }
    if (raw === "#[cfg(test)]" && /^mod \w+ \{$/.test(lines[index + 1] ?? "")) {
      inTests = true;
      continue;
    }
    if (inComment || line.startsWith("/*")) {
      inComment = !line.includes("*/");
      continue;
    }
    if (line !== "" && !line.startsWith("//")) count += 1;
  }
  return count;
}

/** What a source file breaks; `path` is relative to `rust/crates/`, or `modules/<name>/...` or `shared/<name>/...`, with `/`. */
export function sourceViolations(path: string, source: string): string[] {
  const found: string[] = [];
  if (source.includes(EM_DASH)) found.push(`${path}: em dash`);
  if (!path.includes("/src/")) return found;
  if (path.startsWith("job-runtime/") && /\bfdash_adapters::(server\b|\{[^}]*\bserver\b)/.test(source)) {
    found.push(`${path}: uses fdash_adapters::server (only the server process writes state)`);
  }
  if (path.includes("/generated/")) return found;
  const lines = rustCodeLines(source);
  if (lines > MAX_LINES) found.push(`${path}: ${lines} lines of code, more than ${MAX_LINES}`);
  if (!/^\/\/! (?!Counterpart of|No counterpart)\S/.test(source)) {
    found.push(`${path}: the first line does not say what the file is for`);
  }
  return found;
}
