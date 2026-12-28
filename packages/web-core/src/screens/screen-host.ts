import type { ErrorBody, ScreenCall, ScreenFile, ScreenOpening, VfsPathDto } from "@fdash-app/contracts";
import { inFolderOf } from "../plugins/frame-answers.ts";
import type { FoundJob, FrameTask } from "../plugins/frame-calls.ts";
import { WRONG_VIEWER } from "../plugins/held-calls.ts";
import type { ClientResult } from "../ports/core-client.ts";
import type { NotForgotten, ScreenNews } from "./notices.ts";
import type { RememberedValues } from "./remembered-values.ts";
import type { ScreenSession } from "./screen-session.ts";

type Refusal = ErrorBody | null;

/** What fdash does for a screen: the shell with its tabs, dialogs and jobs. A refusal says why something was not done. */
export interface ScreenHost {
  /** What the screen is opened with now: a tab that saved a state gives that. */
  opening(): ScreenOpening;
  /**
   * Nobody sees the screen yet, as it may be the wrong one for its file (`rightViewer`): `false` when it turns out to be. `undefined`
   * once that is known.
   */
  whenRight(): Promise<boolean> | undefined;
  /** Whether the user is in the screen now. */
  isAttended(): boolean;
  /** `null` forgets what was saved. */
  saveState(state: unknown): Refusal;
  startTask(task: FrameTask): Promise<ClientResult<{ readonly id: string }>>;
  cancelTask(jobId: string): Promise<ClientResult<unknown>>;
  findJob(jobId: string): Promise<FoundJob>;
  openSettings(property: string | undefined): Refusal;
  showFile(path: VfsPathDto, isOpened: boolean): Refusal;
  chooseFiles(title: string | undefined): Promise<readonly ScreenFile[] | ErrorBody>;
  close(): void;
  /** A viewer's screen shows this file of the folder now. */
  showing(path: VfsPathDto): void;
  /** Sends the files around the shown one ({@link ScreenClient.tell}), now and whenever they are others. */
  tellAround(): void;
  /** Tells the user something that the screen itself cannot show, such as when its tab is closed. */
  tell(news: ScreenNews | NotForgotten): void;
}

const ASK_AGAIN_MS = 2_000;

/** What a call of the plugin led to. */
export type CallAnswer =
  | { readonly result: unknown /** The screen waits to hear of this job. */; readonly job?: string }
  | { readonly error: ErrorBody };

const DONE: CallAnswer = { result: null };
const refusedOr = (error: Refusal): CallAnswer => (error === null ? DONE : { error });

/**
 * What a screen that nobody sees yet has to wait with, as a page has (`heldCalls`): what changes something, takes the user elsewhere
 * or is told to them. A new call has to be put into one of the two groups.
 */
const WAITS: Readonly<Record<ScreenCall["name"], boolean>> = {
  around: false,
  followTask: false,
  textView: false,
  startTask: true,
  cancelTask: true,
  saveState: true,
  remember: true,
  openSettings: true,
  showFile: true,
  chooseFiles: true,
  focus: true,
  showing: true,
  close: true,
};

const errorOf = (failed: Extract<ClientResult<unknown>, { ok: false }>["error"]): ErrorBody =>
  failed.kind === "api"
    ? { code: failed.code, message: failed.message }
    : { code: failed.kind === "protocol" ? "PROTOCOL_ERROR" : "IO_ERROR", message: failed.message };

/** Does what a plugin asked for its screen. */
export async function answerTo(
  call: ScreenCall,
  host: ScreenHost,
  screen: Pick<ScreenSession, "focus" | "texts">,
  remembered: Pick<RememberedValues, "add">,
  wait: (ms: number) => Promise<void>,
): Promise<CallAnswer> {
  const right = WAITS[call.name] ? host.whenRight() : undefined;
  if (right !== undefined && !(await right)) return { error: WRONG_VIEWER };
  switch (call.name) {
    case "startTask": {
      const { taskId, title } = call;
      const input = call.input as FrameTask["input"];
      const started = await host.startTask({ taskId, input, ...(title === undefined ? {} : { title }) });
      if (!started.ok) return { error: errorOf(started.error) };
      const { id } = started.value;
      return { result: { jobId: id }, job: id };
    }
    case "cancelTask": {
      const found = await host.findJob(call.jobId);
      if (found === "unknown") return { error: { code: "IO_ERROR", message: "The server was not reached" } };
      // As for a page: the job of a plan is the user's, and other jobs are none of the plugin's business.
      if (found === "gone" || found.kind !== "task")
        return { error: { code: "NOT_FOUND", message: "This plugin has no such task" } };
      const asked = await host.cancelTask(call.jobId);
      return asked.ok ? DONE : { error: errorOf(asked.error) };
    }
    case "followTask":
      return followed(call.jobId, host, wait);
    case "saveState":
      return refusedOr(host.saveState(call.state));
    case "remember":
      return refusedOr(await remembered.add(call));
    case "openSettings":
      return refusedOr(host.openSettings(call.property));
    case "showFile":
      return refusedOr(host.showFile(call.path, call.open === true));
    case "chooseFiles": {
      const files = await host.chooseFiles(call.title);
      return "code" in files ? { error: files } : { result: { files } };
    }
    case "focus": {
      // Who went on to something else is not taken back.
      if (!host.isAttended() || screen.focus(call.field)) return DONE;
      const message = `The screen has no field or text with the key '${call.field}' to use`;
      return { error: { code: "NOT_FOUND", message } };
    }
    case "around":
    case "showing": {
      const shown = host.opening().file?.path;
      if (shown === undefined)
        return { error: { code: "PERMISSION_DENIED", message: "Only a viewer shows a file" } };
      if (call.name === "around") host.tellAround();
      else if (inFolderOf(call.path, shown)) host.showing(call.path);
      else {
        const message = "A viewer shows only files of the folder it was opened in";
        return { error: { code: "PERMISSION_DENIED", message } };
      }
      return DONE;
    }
    case "textView":
      return screen.texts.act(call.view, call.act);
    case "close":
      host.close();
      return DONE;
  }
}

async function followed(
  job: string,
  host: ScreenHost,
  wait: (ms: number) => Promise<void>,
): Promise<CallAnswer> {
  let found = await host.findJob(job);
  while (found === "unknown") {
    // The core was not reached, which says nothing of the job.
    await wait(ASK_AGAIN_MS);
    found = await host.findJob(job);
  }
  if (found === "gone")
    return { error: { code: "NOT_FOUND", message: "fdash does not know this job any more" } };
  return { result: found, job };
}
