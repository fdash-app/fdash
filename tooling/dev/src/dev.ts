import { mkdirSync } from "node:fs";
import { join } from "node:path";
import { fileURLToPath } from "node:url";
import { createServer, type ViteDevServer } from "vite";
import { cargoVersion } from "../../rust/cargo.mjs";
import { coreBuilds } from "./core-builds.ts";
import { startLeashed } from "./leashed.ts";
import { onStopSignals } from "./stop-signals.ts";
import { storageEnv } from "./storage.ts";
import { Supervisor } from "./supervisor.ts";
import { watchSources } from "./watch-sources.ts";

/**
 * `pnpm dev`: the core and the web app's dev server together. The core is built first and after
 * every change of its sources, and starts again after a good build; the web app updates itself. Everything
 * ends with this process.
 */
const repo = fileURLToPath(new URL("../../..", import.meta.url));
const log = (message: string) => process.stdout.write(`[dev] ${message}\n`);

if (cargoVersion() === undefined) process.exit(1);

const config = process.env.FDASH_CONFIG ?? join(repo, "config/fdash.toml");
// Without `FDASH_STORAGE` the core would show the drives of this machine, so `pnpm dev` gives it a folder of its
// own. `FDASH_STORAGE=drives` asks for the drives (docs/testing.md "Storage of a test core").
const files = join(repo, "config/files");
const storage = process.env.FDASH_STORAGE ?? storageEnv([{ id: "files", dir: files }]).FDASH_STORAGE;
if (process.env.FDASH_STORAGE === undefined) mkdirSync(files, { recursive: true });
log(`Storage: ${storage}`);

const ending = new AbortController();
const builds = coreBuilds(repo, ending.signal);
let web: ViteDevServer | undefined;
const supervisor = new Supervisor({
  start: () => {
    const { command, env } = builds.server();
    return startLeashed({ command, env: { FDASH_CONFIG: config, FDASH_STORAGE: storage, ...env } });
  },
  log,
  exit: (code) => void Promise.resolve(web?.close()).finally(() => process.exit(code)),
  development: { build: () => builds.build(), watch: (onChange) => watchSources(builds.sources, onChange) },
});
onStopSignals((fromTerminal) => {
  ending.abort();
  supervisor.stop(fromTerminal);
});

log("Building the core; from nothing that takes a few minutes");
await supervisor.start();
// Only now: while the core is built, every request of an open page would fail in the log.
web = await createServer({ root: join(repo, "apps/web") });
await web.listen();
web.printUrls();
