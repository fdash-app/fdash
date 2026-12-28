import type { FrameJob, JsonValue, pluginRuntime, ScreenMessage } from "@fdash-app/contracts";
import type { OpenScreenFile } from "./open-files.ts";
import type { Handled, Parts } from "./part.ts";
import type { ScreenTask } from "./screen-tasks.ts";
import type { AnyState } from "./state.ts";

/** A file or folder handed to the screen. */
export interface ScreenItem {
  /** Says which file it is: for `rowKey` and to compare. `fileKey(path)` answers the same. */
  readonly key: string;
  /** As the tasks and plans of the plugin take it. */
  readonly path: pluginRuntime.VfsPath;
  readonly displayName: string;
  readonly kind: "file" | "directory" | "symlink" | "other";
}

/** The plugin's data for this user, the same that its tasks have as `t.kv` with the scope `user`. */
export interface ScreenKv {
  /** `undefined` when nothing is stored. */
  get(key: string): Promise<JsonValue | undefined>;
  /** `otherwise` when nothing is stored, or something of another kind (a text, a number, a list, an object). */
  get<T>(key: string, otherwise: T): Promise<T>;
  /** Any JSON. */
  set(key: string, value: unknown): Promise<void>;
  delete(key: string): Promise<void>;
  /** The keys, sorted, only those that begin with `prefix` when there is one. */
  list(prefix?: string): Promise<string[]>;
}

/**
 * `shown`: its preview is open. `waiting`: it waits at its job until the user looks. `closed`: the user put the preview away.
 * `started`: they agreed, and a job of its own runs it (`onJob`).
 */
export type PlanState = Extract<ScreenMessage, { type: "plan" }>["state"];

/** What fdash gives a screen. The view is drawn again after each of its answers. */
export interface ScreenContext {
  /**
   * What was marked when the screen was opened, else the item under the cursor. `undefined` when fdash does not know it
   * any more: it forgets the files when it is started again.
   */
  readonly files: readonly ScreenItem[] | undefined;
  /** The language of fdash, such as `en`. */
  readonly locale: string;
  /**
   * Where the user is on the screen, for this tab: the states have their values again when the screen is opened again, after a restart of
   * the plugin or of fdash. `savedState({ step: state("source") })`, once for a screen. JSON of at most 16 KiB; what is large belongs into
   * `kv`.
   */
  savedState<T extends Readonly<Record<string, AnyState>>>(states: T): T;
  /**
   * How the user likes the screen, in every tab and after a week: `remembered({ wrap: state(true) })`, once for a screen. fdash stores
   * each value under its name after it changed, for the user, and for computers and phones apart; "Reset" of the user takes them back to
   * how they begin. It is no place for the user's data, which belongs into `kv`. JSON of at most 16 KiB (plugin API 0.6.3).
   *
   * A value that has another kind than before, as in a new version of the plugin, keeps the one it begins with. Of a text only that it
   * is one is known: check yourself whether a choice is still offered.
   */
  remembered<T extends Readonly<Record<string, AnyState>>>(states: T): T;
  readonly kv: ScreenKv;
  /** The plugin's settings, secrets included; a field that was never saved has the default of the manifest. */
  settings(): Promise<JsonValue>;
  /**
   * Changes the named settings of the plugin and answers all of them, as {@link settings} does (plugin API 0.6.3). On a
   * phone the values are for phones, elsewhere for every device where the user set no other. One that holds already is
   * not saved. Rejects with the code `invalidInput` for a field that is not in `contributes.settings`, is secret or does
   * not take the value; nothing changes then. Every open screen and page of the plugin hears of a change, this one too.
   */
  saveSettings(values: Readonly<Record<string, unknown>>): Promise<JsonValue>;
  /** Starts a task of the plugin; `input` is any JSON, `title` what the job is called. */
  startTask(taskId: string, input?: unknown, title?: string): Promise<ScreenTask>;
  /**
   * Starts a task and waits until it ended well; it rejects with the reason when it did not. For a task whose progress the
   * screen need not show: the jobs bar does, and the button is busy.
   */
  runTask(taskId: string, input?: unknown, title?: string): Promise<void>;
  /**
   * A task that was started before the screen was opened again, by its `jobId`. When fdash does not know it any more it has
   * ended, with an error that says so.
   */
  followTask(jobId: string, title?: string): ScreenTask;
  /** Cancels a task by its `jobId`, one of an earlier opening too. The job of a plan is the user's to cancel. */
  cancelTask(jobId: string): Promise<void>;
  /** All jobs of the plugin, tasks and plans: how they are now, then each change. */
  onJob(listener: (job: FrameJob) => void): void;
  /** Opens the settings of the plugin for the user, at one setting when it is named. */
  openSettings(property?: string): Promise<void>;
  /** The settings changed, by the user or by a page or screen of the plugin, on any device; read them again. */
  onSettingsChanged(listener: () => Handled): void;
  /** Puts the cursor on a file in the other panel, or with `open` opens it in its viewer. The plugin has to be allowed to read it. */
  showFile(path: ScreenItem["path"], options?: { readonly open?: boolean }): Promise<void>;
  /** The user chooses files and folders in fdash; an empty list when they chose none. */
  chooseFiles(title?: string): Promise<readonly ScreenItem[]>;
  /**
   * Opens a file to read it, and to hear when it changes: `const log = await openFile(files[0].path); log.onChange(...)`
   * (plugin API 0.6.3). The plugin needs `"fs": "read"`, and rejects with the code `notFound` when there is no such file.
   */
  openFile(path: ScreenItem["path"]): Promise<OpenScreenFile>;
  /**
   * Puts the focus into a field by its `key`, once, and selects what is in it, so that typing replaces it: a field of the open
   * dialog, else the first one in the screen. It may appear with the same change: `isOpen = true; return focus("find");`. It
   * rejects when there is no such field. A user who is not in the screen any more stays where they are. Said while the screen opens,
   * it is for the first view.
   */
  focus(key: string): Promise<void>;
  /** What becomes of a plan that a task of the plugin proposed. */
  onPlan(listener: (planId: string, state: PlanState) => Handled): void;
  /** The user dropped files of a panel onto the screen. */
  onFilesDropped(listener: (files: readonly ScreenItem[]) => Handled): void;
  /** Runs something once after a while, not after the screen was closed. What it answers takes it back. */
  after(ms: number, run: () => Handled): () => void;
  /** Draws again after something fdash does not see: a promise of your own, a `setTimeout`. */
  redraw(): void;
  onClose(listener: () => void): void;
  /** Closes the tab. */
  close(): Promise<void>;
  readonly log: pluginRuntime.PluginHostImports["log"];
}

/** Says what the screen shows now. It only reads: it runs again after everything that happened. */
export type View = () => Parts;

/** A view with shortcuts that belong to no element. */
export interface ViewWithShortcuts {
  readonly view: View;
  /**
   * What the keys of a shortcut do, by its name in the manifest. An element with the same `shortcut` goes before it, and while a
   * dialog is open only its elements have keys. What a handler throws stands above the screen.
   */
  readonly shortcuts: Readonly<Record<string, () => Handled>>;
}

/** A screen of a plugin, for `definePlugin({ screens: { "<id>": ... } })`. */
export interface ScreenDefinition {
  readonly open: (context: ScreenContext) => View | ViewWithShortcuts | Promise<View | ViewWithShortcuts>;
}

/**
 * A screen that fdash draws. `open` runs once for each opened one: its variables and states are how it is, and it answers the view, with
 * its `shortcuts` when keys do something that no element does.
 * Until it has, fdash says that the screen loads.
 *
 * ```ts
 * export const greeting = screen(async ({ kv }) => {
 *   const name = state(await kv.get("name", ""));
 *   return () => [
 *     ui.textField("Your name").bind(name),
 *     ui.button("Save", () => kv.set("name", name.get()), { style: "primary" }),
 *   ];
 * });
 * ```
 */
export const screen = (open: ScreenDefinition["open"]): ScreenDefinition => ({ open });
