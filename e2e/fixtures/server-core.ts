import { resolve } from "node:path";
import { repositoryServer } from "../../tooling/dev/src/repository-core.ts";

const { command, env } = repositoryServer(resolve("."));

/** The server the specs run against. */
export const SERVER_CORE = {
  /** What is built besides `pnpm build:e2e`: the core, and the samples in Rust that `make-e2e-root.mjs` installs. */
  build: "node tooling/rust/cargo.mjs && node tooling/rust-plugins/build-plugins.mjs sample-screens",
  /** The command of the server as a shell takes it. */
  command: command.map((part) => `"${part}"`).join(" "),
  /** What this server must know besides the deployment variables. */
  env,
};
