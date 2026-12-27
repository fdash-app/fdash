// Builds the text logic for the web app: the crate `fdash-text-web` as WebAssembly, made small by wasm-opt, and puts it
// where the web app takes it from. `--also <crate>` builds another crate the same way and only says how large it is.
import { spawnSync } from "node:child_process";
import { createHash } from "node:crypto";
import { existsSync, mkdirSync, readFileSync, writeFileSync } from "node:fs";
import { dirname, join, resolve } from "node:path";
import { fileURLToPath } from "node:url";
import { brotliCompressSync, gzipSync } from "node:zlib";

const NATIVE = resolve(dirname(fileURLToPath(import.meta.url)), "..");
const REPOSITORY = resolve(NATIVE, "../..");
const TARGET = "wasm32-unknown-unknown";
const PLACE = join(REPOSITORY, "apps/web/src/infrastructure/text-logic/text-logic.wasm");

/** wasm-opt of binaryen: pinned, in the cache of the repository as the clang of `tooling/rust-plugins`. */
const VERSION = "version_134.a";
const ARCHIVES = {
  "linux-x64": ["x86_64-linux", "1d36402f83ccef82f7d53ed5cc4a1f55b73b4e9e141e469397cdcdc33d46f6dd"],
  "win32-x64": ["x86_64-windows", "ef0abc38c2ff255e767709ee8796597bfb728f3eb5715eed9041b6398ac7ed16"],
};

/** What the compiler uses of WebAssembly, which it does not write into a stripped module. */
const FEATURES = [
  "bulk-memory",
  "nontrapping-float-to-int",
  "sign-ext",
  "mutable-globals",
  "multivalue",
  "reference-types",
].map((name) => `--enable-${name}`);

const run = (command, args, options = {}) => {
  const { status, error } = spawnSync(command, args, { stdio: "inherit", ...options });
  if (status !== 0) throw error ?? new Error(`${command} ended with ${String(status)}`);
};

async function wasmOpt() {
  const cache = join(REPOSITORY, "node_modules/.cache", `binaryen-${VERSION}`);
  const tool = join(cache, "bin", process.platform === "win32" ? "wasm-opt.exe" : "wasm-opt");
  if (existsSync(tool)) return tool;
  const archive = ARCHIVES[`${process.platform}-${process.arch}`];
  if (archive === undefined) throw new Error("There is no pinned wasm-opt for this computer.");
  const [name, digest] = archive;
  const url = `https://github.com/WebAssembly/binaryen/releases/download/${VERSION}/binaryen-${VERSION}-${name}.tar.gz`;
  const answer = await fetch(url);
  if (!answer.ok) throw new Error(`${url}: HTTP ${String(answer.status)}`);
  const bytes = Buffer.from(await answer.arrayBuffer());
  if (createHash("sha256").update(bytes).digest("hex") !== digest) throw new Error(`${url} is another file`);
  mkdirSync(cache, { recursive: true });
  // Relative names: some versions of tar take `C:` for the name of a computer.
  writeFileSync(join(cache, "archive.tar.gz"), bytes);
  run("tar", ["-xzf", "archive.tar.gz", "--strip-components=1", `binaryen-${VERSION}/bin`], { cwd: cache });
  return tool;
}

async function build(crate) {
  run("cargo", ["build", "--profile", "web", "--target", TARGET, "-p", crate], { cwd: NATIVE });
  const built = join(NATIVE, "target", TARGET, "web", `${crate.replaceAll("-", "_")}.wasm`);
  const small = built.replace(/\.wasm$/, ".small.wasm");
  run(await wasmOpt(), [...FEATURES, "-Oz", "--strip-debug", "--strip-producers", built, "-o", small]);
  const bytes = readFileSync(small);
  const sizes = {
    raw: bytes.length,
    gzip: gzipSync(bytes, { level: 9 }).length,
    brotli: brotliCompressSync(bytes).length,
  };
  console.log(crate, sizes);
  return bytes;
}

const also = process.argv.indexOf("--also");
if (also > 0) await build(process.argv[also + 1]);
else writeFileSync(PLACE, await build("fdash-text-web"));
