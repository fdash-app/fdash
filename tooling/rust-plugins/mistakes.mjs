// What the compiler says about the mistakes that authors of screens in Rust make: each example in
// packages/fdash-plugin-sdk/mistakes says it at its top, in lines that begin with `//~`.
//   node mistakes.mjs [--update]
// --update writes them again; read them then as an author would.
import { spawnSync } from "node:child_process";
import { readdirSync, readFileSync, writeFileSync } from "node:fs";
import { join } from "node:path";
import { parseArgs } from "node:util";
import { repo, target, workspace } from "./plugins.mjs";

const CRATE = "fdash-screen-mistakes";
const EXAMPLES = join(repo, "packages/fdash-plugin-sdk/mistakes/examples");
const MARK = "//~ ";
/** The end of every failed build, and where a long type or a lint is explained. */
const OF_EVERY_BUILD =
  /^(aborting due to|For more information|Some errors have|`#\[warn|the full name for|consider using `--verb)/;

/** What an author reads first: the message, what stands at the place, and the notes without a place of their own. */
function saidIn({ level, message, spans, children }) {
  const labels = spans.filter((span) => span.is_primary && span.label !== null).map((span) => span.label);
  const notes = children.filter((child) => child.level === "note" && child.spans.length === 0);
  const texts = [...labels, ...notes.map((note) => note.message)].filter(
    (text) => !OF_EVERY_BUILD.test(text),
  );
  return [`${level}: ${message}`, ...texts].flatMap((text) =>
    // A closure's type has its place in the file, which its own lines at the top would move.
    text.replaceAll(/\.rs:\d+:\d+/g, ".rs").split("\n"),
  );
}

/** By the name of the example. */
function compile() {
  const args = [
    "check",
    "--locked",
    "--keep-going",
    "--examples",
    "--package",
    CRATE,
    "--message-format=json",
  ];
  const { stdout, stderr, error } = spawnSync("cargo", args, {
    cwd: workspace,
    encoding: "utf8",
    maxBuffer: 1 << 28,
    env: { ...process.env, CARGO_TARGET_DIR: target },
  });
  if (error !== undefined) throw error;
  const said = new Map();
  for (const line of stdout.split("\n").filter((text) => text.startsWith("{"))) {
    const { reason, target: built, message } = JSON.parse(line);
    if (reason !== "compiler-message" || OF_EVERY_BUILD.test(message.message)) continue;
    if (!built.kind.includes("example")) throw new Error(message.rendered);
    said.set(built.name, [...(said.get(built.name) ?? []), ...saidIn(message)]);
  }
  if (said.size === 0) throw new Error(stderr);
  return said;
}

/** Answers what differs, one text for each example. */
export function checkMistakes(isUpdate = false) {
  const said = compile();
  const problems = [];
  for (const file of readdirSync(EXAMPLES)) {
    const path = join(EXAMPLES, file);
    const lines = readFileSync(path, "utf8").split("\n");
    const known = lines.filter((line) => line.startsWith("//~")).map((line) => line.slice(MARK.length));
    const now = (said.get(file.replace(".rs", "")) ?? ["nothing at all"]).map((line) => line.trimEnd());
    if (known.join("\n") === now.join("\n")) continue;
    if (isUpdate) {
      const rest = lines.slice(1).filter((line) => !line.startsWith("//~"));
      const marked = now.map((line) => `${MARK}${line}`.trimEnd());
      writeFileSync(path, [lines[0], ...marked, ...rest].join("\n"));
    } else problems.push(`${file}: the compiler says\n${now.map((line) => `  ${line}`).join("\n")}`);
  }
  return problems;
}

if (import.meta.main) {
  const { values } = parseArgs({ options: { update: { type: "boolean" } } });
  const problems = checkMistakes(values.update);
  for (const problem of problems) console.error(problem);
  if (problems.length > 0) process.exitCode = 1;
}
