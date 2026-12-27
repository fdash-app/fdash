/**
 * What web-core does for a plugin's page (frame protocol 2) in chosen cases: the native host must do the same, whatever
 * browser draws the page. The cases of the host itself are in `page-cases.mjs`.
 */

import { PAGE_CASES } from "./page-cases.mjs";
import { TOKEN, written } from "./page-messages.mjs";

const FILE = { rootId: "media", segments: ["a.txt"] };

const URL_ANSWER = { url: "https://files/api/v1/fs/cap?token=a.b", expiresInSeconds: 3600 };

/** What the core or the shell answers when a case says nothing else. */
const ANSWERS = {
  listDirectory: { ok: true, value: { path: FILE, entries: [], complete: true } },
  stat: { ok: true, value: { bogus: true } },
  fileUrl: { ok: true, value: URL_ANSWER },
  textUrl: { ok: true, value: URL_ANSWER },
  rendition: { ok: true, value: {} },
  settings: { ok: true, value: { size: "auto" } },
  saveSettings: { ok: true, value: { size: "small" } },
  startTask: { ok: true, value: { jobId: "job-1" } },
  "data.get": { ok: true, value: { value: 1 } },
  "data.list": { ok: true, value: { keys: ["a"] } },
};
const DONE = { ok: true, value: null };

/** What the native host does not offer (`NOT_OFFERED` in `page/rules.rs`). */
const NOT_OFFERED = new Set(["frame.viewer.neighbours"]);

function offered(message) {
  if (message.type !== "init") return message;
  return { ...message, capabilities: message.capabilities.filter((name) => !NOT_OFFERED.has(name)) };
}

/** A page host with everything it does written down. */
class Recorder {
  constructor(core, page) {
    this.held = new Set(page.hold ?? []);
    this.answers = { ...ANSWERS, ...page.answers };
    this.waiting = [];
    this.out = this.nothing();
    const ask =
      (name) =>
      (...args) =>
        this.ask(name, args);
    const { file, files, state, renditionFrame, start = {} } = page;
    this.host = new core.FrameHost({
      token: TOKEN,
      start: {
        pluginId: "text-viewer",
        slot: page.slot ?? "viewer",
        theme: { "--fd-bg": "#fff" },
        locale: "en",
        appKeys: ["Escape", "F3"],
        device: "computer",
        shown: true,
        ...(file === null ? {} : { file: file ?? { path: FILE, displayName: "a.txt", size: 5 } }),
        ...(files === undefined ? {} : { files }),
        ...(state === undefined ? {} : { state }),
        ...start,
      },
      readsFiles: page.readsFiles ?? true,
      usesSettings: page.usesSettings ?? false,
      runsTasks: page.runsTasks ?? false,
      ...(renditionFrame === undefined ? {} : { renditionFrame }),
      calls: {
        ...Object.fromEntries(
          [
            ...["listDirectory", "stat", "fileUrl", "textUrl", "invokeCommand", "openPath", "showMessage"],
            ...["showing", "settings", "saveSettings", "saveState", "startTask", "cancelTask"],
          ].map((name) => [name, ask(name)]),
        ),
        rendition: (path, edge, facts) => this.ask("rendition", [path, edge, facts === true]),
        findJob: ask("findJob"),
        data: Object.fromEntries(["get", "set", "delete", "list"].map((name) => [name, ask(`data.${name}`)])),
      },
      post: (message) => this.out.posted.push(offered(message)),
      onKey: (chord) => this.out.keys.push(chord),
      onFocusLeave: () => {
        this.out.left += 1;
      },
    });
  }

  nothing() {
    return { posted: [], calls: [], keys: [], left: 0 };
  }

  ask(name, args) {
    this.out.calls.push([name, ...args.map((arg) => arg ?? null)]);
    const answer = this.answers[name] ?? DONE;
    if (!this.held.has(name)) return Promise.resolve(answer);
    return new Promise((resolve) => {
      this.waiting.push({ name, resolve });
    });
  }

  do([kind, value]) {
    const { host } = this;
    switch (kind) {
      case "receive":
        return host.receive(written(value));
      case "context":
        return host.contextChanged(value);
      case "jobs":
        return host.jobsChanged(value);
      case "dropped":
        return host.filesDropped(value);
      case "theme":
        return host.theme(value);
      case "focus":
        return host.focusEntered();
      case "close":
        return host.close();
      case "answer": {
        const at = this.waiting.findIndex((call) => call.name === value.call);
        const [call] = this.waiting.splice(at, 1);
        return call.resolve(value.answer);
      }
      default:
        throw new Error(`No step ${kind}`);
    }
  }

  async step(step) {
    if (step !== undefined) this.do(step);
    await new Promise((resolve) => {
      setImmediate(resolve);
    });
    const { host } = this;
    const out = { ...this.out, started: host.started, closed: host.closed };
    this.out = this.nothing();
    return out;
  }
}

async function hostCases(core) {
  const cases = [];
  for (const { name, page = {}, steps } of PAGE_CASES) {
    const recorder = new Recorder(core, page);
    const first = await recorder.step();
    const done = [];
    for (const step of steps) done.push({ do: step, out: await recorder.step(step) });
    cases.push({ name, page, first, steps: done });
  }
  return cases;
}

function keys(core, { VIEWER_KIND }, { PAGE_KIND }) {
  const keymap = core.buildKeymap({ ...core.DEFAULT_DESKTOP_KEYMAP, "tab.next": ["Ctrl+Tab", "N"] });
  const at = { rootId: "media", segments: [] };
  const tab = (kind, kindData) => ({ kindId: kind.id, kindData });
  const file = tab(VIEWER_KIND, { viewerId: "a.b", path: FILE, opener: null, state: null });
  const own = tab(PAGE_KIND, {
    pageId: "a.b",
    title: "A",
    folder: at,
    files: null,
    opener: null,
    state: null,
  });
  return [file, own].flatMap((kind) =>
    [true, false].map((canFocusOther) => ({
      isViewer: kind === file,
      canFocusOther,
      keys: [
        ...core.pageKeys(
          { ...core.createTab("t", null, core.DEFAULT_TAB_DEFAULTS), ...kind },
          keymap,
          () => canFocusOther,
        ),
      ].sort(),
    })),
  );
}

/** A walk through tabs that show pages, with what stays loaded after each step. */
function kept(core) {
  let seed = 7;
  const random = (below) => {
    seed = (Math.imul(seed, 1_103_515_245) + 12_345) >>> 0;
    return (seed >>> 8) % below;
  };
  const all = ["a", "b", "c", "d", "e"].map((tabId) => ({ tabId, page: "x" }));
  let state = core.NO_FRAMES;
  return Array.from({ length: 80 }, () => {
    const pick = () => ({ ...all[random(5)], page: ["x", "y"][random(8) === 0 ? 1 : 0] });
    const shown = Array.from({ length: random(3) }, pick).filter(
      (key, index, keys) => keys.findIndex((each) => each.tabId === key.tabId) === index,
    );
    const open = [
      ...shown,
      ...all.filter((key) => random(4) > 0 && !shown.some((each) => each.tabId === key.tabId)),
    ];
    const event =
      random(6) === 0 ? { type: "retry", tabId: all[random(5)].tabId } : { type: "tabs", shown, open };
    state = core.keepFrames(state, event, { hidden: 1 });
    return { event, frames: state.frames.map(({ id, key, visible }) => ({ id, ...key, visible })) };
  });
}

const VIEWER = {
  title: "A viewer",
  page: "ui/index.html",
  fileTypes: [],
  extensions: [],
  mimeTypes: [],
  mobile: true,
};
const plugin = (id, source, viewers, more = {}) => ({
  ...{ id, name: id, version: "1.0.0", source, status: "enabled", commands: [] },
  permissions: { fs: "read", network: [] },
  viewers: viewers.map((viewer, index) => ({ ...VIEWER, id: `${id}.v${index}`, ...viewer })),
  ...more,
});
const PLUGINS = [
  plugin("text-viewer", "builtin", [{ extensions: [".txt", ".log"], mimeTypes: ["text/*"] }]),
  plugin("images", "builtin", [{ extensions: [".png", ".gif"], mimeTypes: ["image/png"] }], {
    capabilities: ["frame.renditions", "frame.settings"],
  }),
  plugin("logs", "installed", [{ extensions: [".log"] }, { extensions: [".tar.gz", ".gz"] }]),
  plugin("every-image", "installed", [{ mimeTypes: ["image/*"] }], {
    permissions: { fs: "none", network: [] },
  }),
  plugin("off", "installed", [{ extensions: [".txt"] }], { status: "disabled" }),
  plugin("tasks", "builtin", [{ extensions: [".pdf"], mobile: false }], {
    capabilities: ["frame.tasks", "frame.drop"],
  }),
];
const NAMES = [
  "a.txt",
  "A.TXT",
  "b.log",
  "c.png",
  "d.gif",
  "e.bmp",
  "f.tar.gz",
  "g.gz",
  ".gz",
  "h.pdf",
  "i.md",
  "j",
  "k.ico",
  "l.x y",
];

/** What the extensions of a list of names say; the native app has a table of its own. */
const MIME_NAMES = [
  ...["txt", "text", "log", "md", "markdown", "csv", "tsv", "html", "htm", "css", "js", "mjs", "xml", "json"],
  ...[
    "yaml",
    "yml",
    "pdf",
    "zip",
    "png",
    "jpg",
    "jpeg",
    "gif",
    "webp",
    "avif",
    "bmp",
    "svg",
    "ico",
    "mp4",
    "m4v",
  ],
  ...["webm", "mkv", "mov", "mp3", "m4a", "flac", "ogg", "opus", "wav", "ts", "exe"],
].map((extension) => `a.${extension}`);

function mimeTypes(core) {
  return MIME_NAMES.map((name) => [name, core.mimeTypeOf(name) ?? null]);
}

function viewers(core) {
  const choices = { ".txt": "logs.v0", ".log": "text-viewer.v0", ".gif": "every-image.v0" };
  return {
    plugins: PLUGINS,
    choices,
    cases: [{}, choices].flatMap((chosen) =>
      NAMES.map((name) => ({
        name,
        hasChoices: chosen === choices,
        viewers: core
          .viewersFor(PLUGINS, {
            name,
            input: "fine",
            fileTypes: { types: [], overrides: {}, order: [] },
            choices: chosen,
          })
          .viewers.map(({ id }) => id),
      })),
    ),
  };
}

const STATES = [
  null,
  1,
  "x",
  { page: 3 },
  { $text: 16_382 },
  { $text: 16_383 },
  { $nested: 32 },
  { $nested: 33 },
  { ž: 'ž\u0001"' },
];

function states(contracts) {
  return STATES.map((state) => {
    const checked = contracts.checkViewState(written(state));
    return { state, problem: checked.ok ? null : checked.problem };
  });
}

function settings(core) {
  const field = (more) => ({ title: "x", ...more });
  const schema = {
    type: "object",
    properties: {
      size: field({ type: "string", default: "auto" }),
      wrap: field({ type: "boolean" }),
      key: field({ type: "string", secret: true }),
      lines: field({ type: "integer", default: 3 }),
    },
  };
  const stored = { schema, values: { wrap: true, lines: 4 }, sets: { phone: { lines: 9 } } };
  const changes = [{ size: "large" }, { key: "x" }, { other: 1 }, {}];
  return {
    stored,
    values: core.pageSettings(stored, "computer"),
    problems: changes.map((values) => ({
      values,
      problem: core.pageSettingsProblem(stored, values) ?? null,
    })),
  };
}

export async function pageVectors(core, load) {
  const contracts = await load("packages/contracts/dist/index.js");
  const viewer = await load("packages/web-core/dist/tab-kinds/viewer/viewer-kind.js");
  const page = await load("packages/web-core/dist/tab-kinds/page/page-kind.js");
  const themes = [
    {
      "--fd-bg": "#fff",
      "--fd-font-sans": '"Segoe UI", ž (x)',
      "--fd-space": "4px",
      bg: "red",
      "--fd-long": "x".repeat(201),
    },
    {},
  ];
  return {
    host: await hostCases(core),
    keys: keys(core, viewer, page),
    kept: kept(core),
    viewers: viewers(core),
    mimeTypes: mimeTypes(core),
    states: states(contracts),
    settings: settings(core),
    fragments: themes.map((theme) => [theme, contracts.frameThemeFragment(theme)]),
    tokens: core.FRAME_THEME_TOKENS,
  };
}
