import {
  type ErrorBody,
  type FrameJob,
  type JsonValue,
  rememberedAfter,
  type ScreenCall,
  type ScreenFile,
  type ScreenOpening,
} from "@fdash-app/contracts";
import type { ScreenDefinition } from "@fdash-app/plugin-sdk/screen";
import type { OpenScreenOptions } from "@fdash-app/plugin-sdk/testing";
import type { CoreClient, CoreSignal, ScreenHost } from "@fdash-app/web-core";
import { FakeScreenFiles } from "../../../packages/plugin-sdk/src/testing/fake-screen-files.ts";
import { screenFile } from "../../../packages/plugin-sdk/src/testing/screen-file.ts";
import { TaskJobs } from "../../../packages/plugin-sdk/src/testing/task-jobs.ts";
import { type Said, TestSession } from "../../../packages/plugin-sdk/src/testing/test-session.ts";
import { TestSettings } from "../../../packages/plugin-sdk/src/testing/test-settings.ts";
import { ViewerList } from "../../../packages/plugin-sdk/src/testing/viewer-list.ts";

/** The plugin whose screens the preview shows, for the shell. */
export const PREVIEW_PLUGIN = "preview";
const TICK_MS = 16;
const OK = { ok: true, value: null } as const;
const errorOf = (error: unknown): ErrorBody => ({
  code: "PLUGIN_ERROR",
  message: error instanceof Error ? error.message : String(error),
});

type Client = Pick<
  CoreClient,
  | "openPluginScreen"
  | "sendScreenMessages"
  | "closePluginScreen"
  | "rememberOnScreen"
  | "forgetOnScreen"
  | "listRemembered"
  | "subscribe"
  | "pluginAssetUrl"
  | "getPluginData"
>;

/** Stands for the core and the shell of fdash: the screen runs in the page, with the data of a sample. */
export class PreviewCore {
  readonly #definition: ScreenDefinition;
  readonly #sample: OpenScreenOptions;
  readonly #jobs: TaskJobs;
  readonly #known = new Map<string, FrameJob>();
  #remembered: Readonly<Record<string, JsonValue>>;
  readonly #onJobs: (jobs: readonly FrameJob[]) => void;
  #tell: (signal: CoreSignal) => void = () => undefined;
  #session: TestSession | undefined;
  #timer: ReturnType<typeof setInterval> | undefined;

  /** Of a viewer's screen: the list its file is in. */
  readonly #list: ViewerList | undefined;
  /** Hands the files around the shown one to the screen. */
  onAround: (around: Extract<Said, { type: "around" }>) => void = () => undefined;

  constructor(
    definition: ScreenDefinition,
    sample: OpenScreenOptions,
    onJobs: (jobs: readonly FrameJob[]) => void,
  ) {
    this.#definition = definition;
    this.#sample = sample;
    this.#remembered = sample.remembered ?? {};
    this.#jobs = new TaskJobs(sample.harness);
    this.#onJobs = onJobs;
    const { file, list, harness } = sample;
    if (file !== undefined && harness !== undefined) this.#list = new ViewerList(harness.files, file, list);
  }

  readonly client: Client = {
    openPluginScreen: async ({ body: { session, opening } }) => {
      this.#open(session, { ...(opening as ScreenOpening), remembered: { ...this.#remembered } });
      return OK;
    },
    sendScreenMessages: async ({ body: { messages } }) => {
      this.#session?.session.receive(messages as Parameters<TestSession["session"]["receive"]>[0]);
      return OK;
    },
    closePluginScreen: async () => {
      this.#close();
      return OK;
    },
    rememberOnScreen: async ({ body }) => {
      const after = rememberedAfter(this.#remembered, body);
      if (!after.ok)
        return { ok: false, error: { kind: "api", code: "VALIDATION_ERROR", message: after.problem } };
      this.#remembered = after.value;
      return OK;
    },
    listRemembered: async () => {
      const screenId = `${PREVIEW_PLUGIN}.screen`;
      const isKept = Object.keys(this.#remembered).length > 0;
      const items = isKept ? [{ screenId, device: "computer" as const }] : [];
      return { ok: true, value: { items } };
    },
    forgetOnScreen: async () => {
      this.#remembered = {};
      return OK;
    },
    subscribe: (listener) => {
      this.#tell = listener;
      return () => undefined;
    },
    // The plugin's own `assets/` are not served here: the place of the picture shows.
    pluginAssetUrl: () => "data:,",
    getPluginData: async ({ query: { key } }) => ({
      ok: true,
      value: { value: this.#session?.kv.get(key) },
    }),
  };

  readonly host: ScreenHost = {
    opening: () => ({
      locale: this.#sample.locale ?? "en",
      ...(this.#list === undefined ? {} : { file: this.#list.opening }),
      ...(this.#sample.files === undefined ? {} : { files: this.#sample.files.map(screenFile) }),
      ...(this.#sample.state === undefined ? {} : { state: this.#sample.state }),
    }),
    whenRight: () => undefined,
    isAttended: () => true,
    showing: (path) => {
      for (const said of this.#list?.showing(path) ?? []) this.#sayAround(said);
    },
    tellAround: () => {
      if (this.#list !== undefined) this.#sayAround(this.#list.asked());
    },
    saveState: () => null,
    startTask: async ({ taskId, input, title }) => {
      const call = {
        name: "startTask",
        id: 0,
        taskId,
        input,
        ...(title === undefined ? {} : { title }),
      } as const;
      try {
        const { jobId } = (await this.#answer(call)) as { readonly jobId: string };
        void this.#follow();
        return { ok: true, value: { id: jobId } };
      } catch (error) {
        return { ok: false, error: { kind: "api", ...errorOf(error) } };
      }
    },
    cancelTask: async (jobId) => {
      await this.#answer({ name: "cancelTask", id: 0, jobId });
      return OK;
    },
    findJob: async (jobId) => this.#known.get(jobId) ?? "gone",
    openSettings: () => null,
    showFile: () => null,
    chooseFiles: async (title) => {
      const call = { name: "chooseFiles", id: 0, ...(title === undefined ? {} : { title }) } as const;
      return ((await this.#answer(call)) as { readonly files: readonly ScreenFile[] }).files;
    },
    close: () => undefined,
    tell: () => undefined,
  };

  #open(session: string, opening: ScreenOpening): void {
    this.#close();
    const { settings: chosen, kv = {}, harness } = this.#sample;
    const settings = harness?.settings ?? new TestSettings(false, undefined);
    if (chosen !== undefined) settings.choose(chosen);
    const running = new TestSession(this.#definition, { ...kv }, opening, {
      settings,
      ...(harness === undefined
        ? {}
        : { stored: harness.kv, files: new FakeScreenFiles(harness.files, true) }),
    });
    this.#session = running;
    let told = 0;
    let toldSettings = settings.version;
    let isPassing = false;
    this.#timer = setInterval(async () => {
      if (isPassing) return;
      isPassing = true;
      await running.pass(TICK_MS);
      isPassing = false;
      if (this.#session !== running) return;
      for (const update of running.updates.slice(told)) this.#event({ session, update: update as JsonValue });
      told = running.updates.length;
      if (toldSettings === settings.version) return;
      toldSettings = settings.version;
      const payload = { pluginId: PREVIEW_PLUGIN, revision: 1 };
      this.#tell({
        type: "event",
        message: { type: "plugin.settings.changed", version: 1, seq: 1, payload },
      });
    }, TICK_MS);
    void running.session.failed.catch((error: unknown) => {
      if (this.#session === running) this.#event({ session, ended: { error: errorOf(error) } });
    });
  }

  #sayAround(said: Said): void {
    if (said.type === "around") this.onAround(said);
  }

  #close(): void {
    clearInterval(this.#timer);
    this.#session?.session.close();
    this.#session = undefined;
  }

  #event(payload: { session: string; update?: JsonValue; ended?: { error: ErrorBody } }): void {
    this.#tell({ type: "event", message: { type: "screen.changed", version: 1, seq: 1, payload } });
  }

  async #answer(call: ScreenCall): Promise<unknown> {
    return (await this.#sample.onCall?.(call)) ?? this.#jobs.answer(call);
  }

  /** Tells how the tasks go that the screen started in the harness of the sample. */
  async #follow(): Promise<void> {
    do {
      for (const said of this.#jobs.take())
        if (said.type === "job") this.#known.set(said.job.jobId, said.job);
      this.#onJobs([...this.#known.values()]);
    } while (await this.#jobs.next());
  }
}
