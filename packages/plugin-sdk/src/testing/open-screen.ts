import {
  type FrameJob,
  type JsonValue,
  rememberedAfter,
  type ScreenCall,
  type ScreenElement,
  type ScreenElementOf,
  type ScreenRow,
  type ScreenTextViewAct,
} from "@fdash-app/contracts";
import type { ScreenDefinition } from "../screen/define-screen.ts";
import type { PlanState, ScreenItem } from "../screen/screen.ts";
import { FakeFiles } from "./fake-files.ts";
import { FakeScreenFiles } from "./fake-screen-files.ts";
import type { PluginHarness } from "./harness.ts";
import { screenFile } from "./screen-file.ts";
import { ShownScreen, type TestRoom } from "./shown-screen.ts";
import { TaskJobs } from "./task-jobs.ts";
import { type Said, TestSession } from "./test-session.ts";
import { TestSettings } from "./test-settings.ts";
import { type SeenEdit, type SeenText, seenEdit, seenText } from "./text-news.ts";
import { ViewerList } from "./viewer-list.ts";

export interface OpenScreenOptions {
  /** The file that a `viewerScreen` is opened with, one of the harness: `"notes/a.txt"`. */
  readonly file?: string;
  /**
   * The files that the user sees in the list they opened it from, in that order, for `viewer.around()`. All files of the folder by
   * their names without it.
   */
  readonly list?: readonly string[];
  /** What was marked when the screen was opened; `path` of a harness makes the paths. */
  readonly files?: readonly ScreenItem[];
  /** What the plugin has stored for the user; not with a harness, which has its own. */
  readonly kv?: Readonly<Record<string, JsonValue>>;
  /** What the user chose in the settings. With a harness that has the manifest, the others have its defaults, and one it does not declare is an error. */
  readonly settings?: JsonValue;
  /** The `state` of a screen that was open before: it comes back with it. */
  readonly state?: JsonValue | undefined;
  /** What the screen has `remembered` for the user, by the names of the states; the `remembered` of a screen that was open before. */
  readonly remembered?: Readonly<Record<string, JsonValue>> | undefined;
  /** Which arrangement of every `ui.byRoom` the user has; `wide` by default. */
  readonly room?: TestRoom;
  /** `en` by default. */
  readonly locale?: string;
  /** Tasks the screen starts run in it, each to its end before the action that started it is over, and share the stored data. */
  readonly harness?: PluginHarness;
  /**
   * The `shortcuts` of the screen in the manifest: a name that the screen uses and that is not among them is an error of the
   * test. The preview takes their `keys`.
   */
  readonly shortcuts?: readonly { readonly id: string; readonly keys?: readonly string[] }[];
  /**
   * Answers what the screen asks of fdash (`chooseFiles`, `showFile`, a `startTask` without a harness, ...); what it throws the
   * screen gets as an error. Without it a task gets a number and waits for `job`, and no file is chosen.
   */
  readonly onCall?: (call: ScreenCall) => unknown;
}

/** Which of several: the row by its key, the table by its label. */
interface InTable {
  readonly table?: string | undefined;
}

/**
 * A screen as the user has it, for tests: things are found by the label or key that the user sees or the author gave, and what
 * is not there or disabled is an error that says what is. Every action ends when the screen has answered it.
 */
export interface OpenedScreen {
  /** Every text on the screen from the top down, labels and cells too. */
  readonly texts: readonly string[];
  /** The element of a type with a label, a title or a text; the only one of the type without. */
  element<T extends ScreenElement["type"]>(type: T, label?: string): ScreenElementOf<T>;
  /** The rows of a table, up to 400, headings among them. */
  rows(table?: string): readonly ScreenRow[];
  /** Presses a button; with `row` one of a row. A question before it is answered with yes. */
  press(label: string, options?: InTable & { readonly row?: string | number }): Promise<void>;
  /** Types into a field, ticks a check box, chooses in a select or a filter by the key of the choice. */
  type(label: string, value: string | boolean): Promise<void>;
  /**
   * The keys of a shortcut, by its name; one whose element is disabled, or that a dialog covers, is an error. The plugin hears nothing of one of a field. `held`: the user keeps
   * the key down, and the keyboard says it so many times more, which counts only where the screen `repeats`.
   */
  shortcut(name: string, options?: { readonly held?: number }): Promise<void>;
  /** Enter in a field with `onSubmit`. `held`: as in {@link OpenedScreen.shortcut}. */
  submit(label: string, options?: { readonly held?: number }): Promise<void>;
  edit(row: string | number, column: string, value: string, options?: InTable): Promise<void>;
  /** Enter on a row, or choosing a card by its key. */
  open(row: string | number, options?: InTable): Promise<void>;
  cursor(row: string | number, options?: InTable): Promise<void>;
  /** `to`: with all rows up to that one. */
  select(
    row: string | number,
    selected: boolean,
    options?: InTable & { readonly to?: string | number },
  ): Promise<void>;
  collapse(row: string | number, collapsed: boolean, options?: InTable): Promise<void>;
  /** Closes the open dialog, else goes back from the details, else closes the panel; with `title` the one that has it. */
  dismiss(title?: string): Promise<void>;
  /** Moves a border with `onChange`; `label` where there are several. */
  moveSplitter(value: number, label?: string): Promise<void>;
  /**
   * The user reads a text of `ui.textView`: how its view is now, as fdash tells it. What is left out is as at the beginning of an empty
   * text; `problem` says why it cannot be read. `goToLine` finds every line, unless `onCall` answers it.
   */
  seeText(news: SeenText, options?: { readonly label?: string }): Promise<void>;
  /**
   * The user edits the text of `ui.textEdit`: how it is now, as fdash tells it. What is left out is as in an empty text that nobody
   * changed; `problem` says why it was not saved.
   */
  seeEdit(news: SeenEdit, options?: { readonly label?: string }): Promise<void>;
  drop(files: readonly ScreenItem[]): Promise<void>;
  /** What became of a plan that a task proposed. */
  plan(planId: string, state: PlanState): Promise<void>;
  /** A job of the plugin changed. */
  job(job: FrameJob): Promise<void>;
  /** The user changed the settings: all they chose. */
  changeSettings(settings: JsonValue): Promise<void>;
  /**
   * Another program writes a file below the root of the harness (`"logs/today.txt"`), or removes it with `undefined`, and a
   * screen that listens hears of it.
   */
  changeFile(path: string, content: string | Uint8Array | undefined): Promise<void>;
  /** The user sees other files in the list, or in another order: a viewer's screen that asked for them hears of it. */
  changeList(files: readonly string[]): Promise<void>;
  /** Lets the time pass; nothing in a test waits for a real clock. */
  pass(ms: number): Promise<void>;
  close(): void;
  /**
   * What the screen asked of fdash so far, `saveState` and `remember` left out. What a button does with a text by itself
   * (`view.findNext`) is there too, with the `id` 0.
   */
  readonly calls: readonly ScreenCall[];
  /** What it saved last with `savedState`; give it to the next `openScreen`. */
  readonly state: JsonValue | undefined;
  /** What fdash remembers for the user by now, by the names of the states. */
  readonly remembered: Readonly<Record<string, JsonValue>>;
  /** The settings as the screen reads them. */
  readonly settings: Readonly<Record<string, JsonValue>>;
  /** What is stored for the user. */
  readonly kv: ReadonlyMap<string, JsonValue>;
  readonly log: readonly string[];
}

/** Opens a screen of `ui` without fdash. */
export async function openScreen(
  definition: ScreenDefinition,
  options: OpenScreenOptions = {},
): Promise<OpenedScreen> {
  const { harness, files, onCall } = options;
  const settings = harness?.settings ?? new TestSettings(false, undefined);
  if (options.settings !== undefined) settings.choose(options.settings);
  // fdash tells every open screen of the plugin of a change, the one that saved it too.
  let heardSettings = settings.version;
  const root = harness?.files ?? new FakeFiles("test", {}, 0, true);
  const list = options.file === undefined ? undefined : new ViewerList(root, options.file, options.list);
  const session = new TestSession(
    definition,
    options.kv ?? {},
    {
      ...(files === undefined ? {} : { files: files.map(screenFile) }),
      ...(list === undefined ? {} : list.opening),
      ...(options.state === undefined ? {} : { state: options.state }),
      ...(options.remembered === undefined ? {} : { remembered: { ...options.remembered } }),
      locale: options.locale ?? "en",
    },
    {
      settings,
      files: new FakeScreenFiles(root, harness?.manifest?.permissions.fs !== "none"),
      ...(harness === undefined ? {} : { stored: harness.kv }),
    },
  );
  const jobs = new TaskJobs(harness);
  const shown = () => new ShownScreen(session.updates, options.room);
  const calls: ScreenCall[] = [];
  let remembered = options.remembered ?? {};
  const declared = options.shortcuts?.map(({ id }) => id);
  let known = 0;

  /** Answers what the screen asked for, asks for all rows, until nothing happens any more. */
  async function settle(): Promise<void> {
    for (;;) {
      const next: Said[] = [];
      for (const { calls: asked = [] } of session.updates.slice(known))
        for (const call of asked) {
          next.push(await answerOf(call));
          if (call.name === "around" && list !== undefined) next.push(list.asked());
          if (call.name === "showing" && list !== undefined) next.push(...list.showing(call.path));
        }
      known = session.updates.length;
      if (heardSettings !== settings.version) next.push({ type: "settings" });
      heardSettings = settings.version;
      const [unknown] = declared === undefined ? [] : shown().unknownShortcuts(declared);
      if (unknown !== undefined)
        throw new Error(`The manifest names no shortcut '${unknown}' for the screen`);
      next.push(...jobs.take(), ...shown().missingRows());
      if (next.length > 0) await session.say(next);
      else if (!(await jobs.next())) return;
    }
  }
  function remember(call: Extract<ScreenCall, { name: "remember" }>): void {
    const after = rememberedAfter(remembered, call);
    if (!after.ok) throw new Error(after.problem);
    remembered = after.value;
  }
  async function answerOf(call: ScreenCall): Promise<Said> {
    if (call.name !== "saveState" && call.name !== "remember") calls.push(call);
    try {
      const own = await onCall?.(call);
      if (call.name === "focus") shown().focus(call.field);
      if (call.name === "remember") remember(call);
      return { type: "answer", call: call.id, result: own ?? jobs.answer(call) ?? {} };
    } catch (error) {
      const message = error instanceof Error ? error.message : String(error);
      return { type: "answer", call: call.id, error: { code: "PLUGIN_ERROR", message } };
    }
  }
  /** Until nothing happens any more, also in the other screens of the harness. */
  async function rest(): Promise<void> {
    await settle();
    await settings.tell();
  }
  const say = async (...said: Said[]) => {
    const [first] = said;
    const own = first && shown().actAt(first);
    if (own !== undefined) {
      const { view, ...act } = own;
      calls.push({ name: "textView", id: 0, view, act: act as ScreenTextViewAct });
      return;
    }
    await session.say(said);
    await rest();
  };
  await session.pass(30);
  // An `open` or a first view that threw is the error of the test.
  await Promise.race([session.session.failed, Promise.resolve()]);
  const stopListening = settings.listen(async () => {
    if (heardSettings !== settings.version) await settle();
  });
  await rest();
  return {
    get texts() {
      return shown().texts();
    },
    element: (type, label) => shown().element(type, label),
    rows: (table) => shown().rowsOf(table),
    press: (label, { row, table } = {}) => say(shown().press(label, row, table)),
    type: (label, value) => say({ type: "change", id: shown().field(label).id, value }),
    shortcut: async (name, { held = 0 } = {}) => {
      const said = shown().shortcut(name);
      if (said !== undefined) await say(said);
      for (let time = 0; time < held; time += 1) {
        const again = shown().heldShortcut(name);
        if (again !== undefined) await say(again);
      }
    },
    submit: async (label, { held = 0 } = {}) => {
      await say({ type: "submit", id: shown().field(label).id });
      for (let time = 0; time < held; time += 1) {
        const again = shown().heldSubmit(label);
        if (again !== undefined) await say(again);
      }
    },
    edit: (row, column, value, { table } = {}) => say(shown().edit(row, column, value, table)),
    open: (row, { table } = {}) => say(shown().open(row, table)),
    cursor: (row, { table } = {}) => say({ type: "cursor", ...shown().row(row, table) }),
    select: (row, selected, { table, to } = {}) =>
      say({
        type: "select",
        ...shown().row(row, table),
        ...(to === undefined ? {} : { to: shown().row(to, table).row }),
        selected,
      }),
    collapse: (row, collapsed, { table } = {}) =>
      say({ type: "collapse", ...shown().row(row, table), collapsed }),
    dismiss: (title) => say({ type: "dismiss", id: shown().inFront(title) }),
    moveSplitter: (value, label) => say({ type: "change", id: shown().splitter(label), value }),
    seeText: (news, { label } = {}) => say(seenText(shown().element("textView", label), news)),
    seeEdit: (news, { label } = {}) => say(seenEdit(shown().element("textEdit", label), news)),
    drop: (dropped) => say({ type: "files", files: dropped.map(screenFile) }),
    plan: (planId, state) => say({ type: "plan", planId, state }),
    job: (job) => say({ type: "job", job }),
    changeSettings: (changed) => {
      settings.choose(changed);
      return rest();
    },
    changeFile: async (path, content) => {
      if (content === undefined) root.remove(path);
      else root.write(path, content);
      await session.pass(30);
      await rest();
    },
    changeList: (files) => {
      if (list === undefined) throw new Error("Only a screen that was opened with a file has a list");
      return say(...list.change(files));
    },
    pass: async (ms) => {
      await session.pass(ms);
      await rest();
    },
    close: () => {
      stopListening();
      session.session.close();
    },
    calls,
    get state() {
      return session.state;
    },
    get remembered() {
      return remembered;
    },
    get kv() {
      return new Map(session.kv);
    },
    get settings() {
      return settings.get();
    },
    log: session.log,
  };
}
