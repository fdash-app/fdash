import { join } from "node:path";
import { expect } from "@playwright/test";
import { type CoreInstance, launch } from "../../tooling/bench/src/core-target.ts";
import { freePort } from "../../tooling/bench/src/free-port.ts";
import { removePath } from "../../tooling/dev/src/remove-path.ts";
import { repositoryServer } from "../../tooling/dev/src/repository-core.ts";
import { buildEditorPlugin, buildScreensPlugin } from "../../tooling/sample-screens/build.mjs";
import { startedWith, stillRunning } from "./desktop-processes.ts";
import { RUN, WORK_ROOT } from "./run-folders.ts";

const CONFIG = join(RUN, "own-core");

/** A core for one test alone, which the test ends in the middle of something. It has the root `work` and the plugins `sample-editor` and `sample-screens`. */
export class OwnCore {
  #running: CoreInstance | undefined;
  readonly #port: number;

  private constructor(port: number) {
    this.#port = port;
  }

  static async start(): Promise<OwnCore> {
    const core = new OwnCore(await freePort());
    await removePath(CONFIG);
    await buildEditorPlugin(join(CONFIG, "plugins", "sample-editor", "1.0.0"));
    // The type of `.lines` files is its.
    await buildScreensPlugin(join(CONFIG, "plugins", "sample-screens", "1.0.0"));
    await core.startAgain();
    return core;
  }

  get origin(): string {
    return `http://127.0.0.1:${this.#port}`;
  }

  /** On the same port and with what the one before stored. */
  async startAgain(): Promise<void> {
    const { command, env } = repositoryServer(process.cwd());
    const spec = { kind: "start", command, cwd: process.cwd(), port: this.#port, keepState: true } as const;
    const extraEnv = { ...env, FDASH_WEB_DIR: "apps/web/dist", FDASH_LOG_LEVEL: "warn" };
    const { instance } = await launch({ ...spec, extraEnv }, CONFIG, [{ id: "work", dir: WORK_ROOT }]);
    this.#running = instance;
  }

  /** Ends the process that runs a plugin of this core, as a crash does. */
  async killPlugin(id: string): Promise<void> {
    const running = this.#running?.pid;
    const hosts = running === undefined ? [] : startedWith(running, `--fdash-plugin=${id}`);
    if (hosts.length === 0) throw new Error(`No process runs the plugin ${id}`);
    for (const pid of hosts) process.kill(pid, "SIGKILL");
    await expect.poll(() => stillRunning(hosts)).toEqual([]);
  }

  /** Ends it at once, as a loss of power does. */
  async kill(): Promise<void> {
    const running = this.#running;
    if (running?.pid === undefined) return;
    this.#running = undefined;
    process.kill(running.pid, "SIGKILL");
    await running.exited;
  }
}
