/**
 * What a plugin's page and the app say to the host of the page (`FrameHost` of web-core). `page` is the page it starts
 * with, `hold` names calls that wait for a step `answer`; each step is one thing that happens.
 */

import { call, key, leave, READY, TOKEN } from "./page-messages.mjs";

const at = (...segments) => ({ rootId: "media", segments });
const FILE = at("a.txt");
const OTHER = at("b.txt");
const SECOND = at("sub", "c.txt");

const HERE = { device: "computer", shown: true };
const CONTEXT = { locale: "en", appKeys: ["Escape", "F3"], ...HERE };
const refusal = (code, message) => ({ ok: false, error: { code, message } });
const good = (value) => ({ ok: true, value });

const RENDITION = {
  url: "https://files/api/v1/fs/rendition?token=r",
  edge: 2048,
  pixelSize: { width: 4000, height: 3000 },
};
const { pixelSize: _, ...UNSIZED } = RENDITION;
const DESKTOP = { width: 1920, height: 1080, devicePixelRatio: 1 };

const PROGRESS = { phase: "working", bytesDone: 0, itemsDone: 0 };
const JOB = { jobId: "job-1", kind: "task", taskId: "scan", status: "running", progress: PROGRESS };
const PLAN_JOB = { jobId: "job-2", kind: "plan", planId: "p", status: "queued", progress: PROGRESS };
const TASKS = { slot: "tab", file: null, runsTasks: true };
const DROPPED = (name) => ({ path: at(name), displayName: name, kind: "file" });

const ENTRY = { path: OTHER, displayName: "b.txt", kind: "file", size: 3, mtimeMs: 0, isHidden: false };

export const PAGE_CASES = [
  {
    name: "ready is answered with init, then the page hears of the theme and the focus",
    steps: [READY, ["theme", { "--fd-bg": "#000" }], ["focus"]],
  },
  {
    name: "a page in a tab gets its files and its state",
    page: { slot: "tab", file: null, files: [DROPPED("a.txt")], state: { page: 3 } },
    steps: [READY],
  },
  {
    name: "the content's address comes with init and is used once",
    steps: [READY, call(1, "file.url", { path: FILE })],
  },
  {
    name: "the content's address still on its way answers the first question",
    page: { hold: ["fileUrl"] },
    steps: [
      READY,
      call(1, "file.url", { path: FILE }),
      ["answer", { call: "fileUrl", answer: good({ url: "/x", expiresInSeconds: 60 }) }],
      call(2, "file.url", { path: FILE }),
      ["answer", { call: "fileUrl", answer: refusal("NOT_FOUND", "gone") }],
    ],
  },
  {
    name: "a failed request made ahead is asked again",
    page: { hold: ["fileUrl"] },
    steps: [
      READY,
      call(1, "file.url", { path: OTHER }),
      call(2, "file.url", { path: FILE }),
      ["answer", { call: "fileUrl", answer: refusal("IO_ERROR", "no") }],
      ["answer", { call: "fileUrl", answer: good({ url: "/b", expiresInSeconds: 60 }) }],
      ["answer", { call: "fileUrl", answer: good({ url: "/a", expiresInSeconds: 60 }) }],
    ],
  },
  {
    name: "a rendition fitted to the frame comes with init",
    page: { renditionFrame: DESKTOP, answers: { rendition: good(UNSIZED) } },
    steps: [READY, call(1, "rendition.url", { path: FILE, edge: 1000 })],
  },
  {
    name: "a rendition is asked for again when the picture is drawn smaller",
    page: {
      renditionFrame: { width: 1280, height: 720, devicePixelRatio: 1 },
      answers: { rendition: good(RENDITION) },
    },
    steps: [READY],
  },
  {
    name: "a rendition on its way answers a question its size covers",
    page: { renditionFrame: DESKTOP, hold: ["rendition"] },
    steps: [
      READY,
      call(1, "rendition.url", { path: FILE, edge: 1500 }),
      ["answer", { call: "rendition", answer: good(UNSIZED) }],
    ],
  },
  {
    name: "a rendition on its way does not answer a question for a larger one",
    page: { renditionFrame: DESKTOP, hold: ["rendition"] },
    steps: [
      READY,
      call(1, "rendition.url", { path: FILE, edge: 3000 }),
      ["answer", { call: "rendition", answer: good(UNSIZED) }],
      ["answer", { call: "rendition", answer: good(RENDITION) }],
    ],
  },
  {
    name: "without a rendition the page hears so",
    page: { renditionFrame: DESKTOP, answers: { rendition: refusal("UNSUPPORTED", "no") } },
    steps: [READY, call(1, "rendition.url", { path: FILE, edge: 1000 })],
  },
  {
    name: "the settings read ahead answer one question",
    page: { usesSettings: true, readsFiles: false },
    steps: [READY, call(1, "settings.get", {}), call(2, "settings.get", {})],
  },
  {
    name: "settings that came before the page was ready answer its question",
    page: { usesSettings: true, hold: ["settings"] },
    steps: [
      ["context", { ...CONTEXT, settings: { size: "large" } }],
      READY,
      call(1, "settings.get", {}),
      ["answer", { call: "settings", answer: good({ size: "old" }) }],
    ],
  },
  {
    name: "settings are saved and the page is not told what it has just heard",
    page: { usesSettings: true },
    steps: [
      READY,
      call(1, "settings.set", { values: { size: "small" } }),
      ["context", { ...CONTEXT, settings: { size: "small" } }],
      ["context", { ...CONTEXT, settings: { size: "large" } }],
      call(2, "settings.set", { values: { size: [1] } }),
    ],
  },
  {
    name: "a change of the context is told whole and its keys count",
    page: { usesSettings: true },
    steps: [
      READY,
      ["context", { locale: "cs", appKeys: ["F4"], ...HERE }],
      ["context", { locale: "cs", appKeys: ["F4"], ...HERE, settings: { size: "auto" } }],
      key("F3"),
      key("F4"),
    ],
  },
  {
    name: "only the newest context is told",
    page: { usesSettings: true, hold: ["settings"] },
    steps: [
      ["answer", { call: "settings", answer: good({ size: "auto" }) }],
      READY,
      ["context", { ...CONTEXT, shown: false }],
      ["context", { ...CONTEXT, locale: "de", settings: { size: "large" } }],
      ["answer", { call: "settings", answer: good({ size: "auto" }) }],
      ["context", { ...CONTEXT, shown: false }],
      ["answer", { call: "settings", answer: refusal("IO_ERROR", "no") }],
    ],
  },
  {
    name: "a page that does not use settings hears none, and nothing twice",
    steps: [
      ["context", { ...CONTEXT, shown: false }],
      READY,
      ["context", { ...CONTEXT, shown: false }],
      ["context", { ...CONTEXT, settings: { size: "large" } }],
    ],
  },
  {
    name: "what is no message of a page is dropped",
    steps: [
      ["receive", null],
      ["receive", "ready"],
      ["receive", { type: "ready", protocolVersion: 1 }],
      ["receive", { type: "rpc.call", token: TOKEN, id: -1 }],
      call(1, "stat", { path: FILE }),
      key("Escape"),
      READY,
      ["receive", { type: "rpc.call", token: TOKEN, id: -1, method: "stat", params: {} }],
      call(1, "no.such", {}),
      ["receive", { type: "other" }],
    ],
  },
  {
    name: "calls are answered with what the core says, as far as the call has it",
    page: { answers: { stat: good({ ...ENTRY, more: 1 }) } },
    steps: [
      READY,
      call(1, "stat", { path: OTHER }),
      call(2, "listDirectory", { path: at() }),
      call(3, "listDirectory", { path: at(), cursor: "c" }),
      call(4, "text.url", { path: FILE }),
      call(5, "openPath", { path: at("sub") }),
      call(6, "showMessage", { level: "warning", text: "Hi" }),
      call(7, "invokeCommand", { commandId: "text-viewer.wrap" }),
    ],
  },
  {
    name: "refused calls",
    page: { answers: { openPath: refusal("CONFLICT", "full") } },
    steps: [
      READY,
      call(1, "stat", { path: "a.txt" }),
      call(2, "stat", { path: OTHER }),
      call(3, "invokeCommand", { commandId: "other.run" }),
      call(4, "invokeCommand", { commandId: "text-viewer.wrap", args: {} }),
      call(5, "task.start", { taskId: "scan", input: 1 }),
      call(6, "openPath", { path: FILE }),
      call(7, "showMessage", { level: "loud", text: "Hi" }),
      call(8, "stat", { $nested: 40 }),
    ],
  },
  {
    name: "a plugin that may not read files",
    page: { readsFiles: false },
    steps: [
      READY,
      ...["listDirectory", "stat", "file.url", "text.url"].map((method, id) =>
        call(id, method, { path: FILE }),
      ),
      call(5, "rendition.url", { path: FILE, edge: 100 }),
      call(6, "showMessage", { level: "info", text: "Hi" }),
    ],
  },
  {
    name: "a page in a tab reads no files, whatever its plugin may",
    page: { slot: "tab", file: null },
    steps: [
      READY,
      call(1, "listDirectory", { path: FILE }),
      call(2, "file.url", { path: FILE }),
      call(3, "viewer.showing", { path: FILE }),
      call(4, "rendition.url", { path: FILE, edge: 0 }),
    ],
  },
  {
    name: "a viewer says which file of its folder it shows",
    steps: [
      READY,
      call(1, "viewer.showing", { path: OTHER }),
      call(2, "viewer.showing", { path: SECOND }),
      call(3, "viewer.showing", { path: { rootId: "other", segments: ["b.txt"] } }),
      call(4, "viewer.showing", { path: at() }),
      call(5, "viewer.showing", { path: { ...OTHER, extra: true } }),
      call(6, "viewer.showing", { path: { ...OTHER, mount: { source: OTHER, providerId: "archives.zip" } } }),
    ],
  },
  {
    name: "a viewer saves the state of its file",
    steps: [
      READY,
      call(1, "state.save", { path: FILE, state: { page: 3 } }),
      call(2, "state.save", { state: 1 }),
      call(3, "state.save", { path: FILE, state: { $text: 16 * 1024 } }),
      call(4, "state.save", { path: FILE, state: { $nested: 40 } }),
      call(5, "state.save", { path: FILE, state: null }),
    ],
  },
  {
    name: "a page in a tab saves the state of the tab",
    page: { slot: "tab", file: null },
    steps: [READY, call(1, "state.save", { state: [1] }), call(2, "state.save", { path: FILE, state: 1 })],
  },
  {
    name: "keys the app named go to it, and the focus comes back",
    steps: [READY, key("Escape"), key("F3"), key("F3", { shift: true }), key("KeyA"), leave()],
  },
  {
    name: "a second page in the frame gets nothing",
    steps: [
      READY,
      READY,
      call(1, "file.url", { path: FILE }),
      key("Escape"),
      ["theme", { "--fd-bg": "#000" }],
      ["focus"],
      ["dropped", [DROPPED("a.txt")]],
      ["jobs", [JOB]],
      ["context", { ...CONTEXT, shown: false }],
    ],
  },
  {
    name: "an answer that comes after a second page is dropped",
    page: { hold: ["stat"] },
    steps: [
      READY,
      call(1, "stat", { path: OTHER }),
      READY,
      ["answer", { call: "stat", answer: good(ENTRY) }],
    ],
  },
  ...[
    [
      "a call with a wrong token closes the page's line",
      call(1, "stat", { path: FILE }, "page-token-guessed-wrongly"),
    ],
    [
      "a call without a token closes it",
      ["receive", { type: "rpc.call", id: 1, method: "stat", params: {} }],
    ],
    ["a key without a token closes it", ["receive", { type: "key", code: "Escape" }]],
    ["giving the focus back with a token that is no text closes it", leave(7)],
  ].map(([name, message]) => ({
    name,
    steps: [READY, message, call(2, "stat", { path: FILE }), key("Escape")],
  })),
  {
    name: "files dropped before the page was ready come right after init",
    page: { slot: "tab", file: null },
    steps: [
      ["dropped", [DROPPED("a.txt")]],
      ["dropped", [DROPPED("b.txt")]],
      READY,
      ["dropped", [DROPPED("c.txt")]],
      ["dropped", []],
    ],
  },
  {
    name: "a task is started and the page hears of its job",
    page: TASKS,
    steps: [
      ["jobs", [JOB]],
      READY,
      ["jobs", [JOB]],
      call(1, "task.start", { taskId: "scan", input: { folder: "a" }, title: "Scan" }),
      ["jobs", [{ ...JOB, status: "succeeded", planId: "p" }, PLAN_JOB]],
      call(2, "task.start", { taskId: "scan", input: { $nested: 40 } }),
      call(3, "task.start", { taskId: "", input: 1 }),
    ],
  },
  {
    name: "only a task of the plugin is cancelled",
    page: TASKS,
    steps: [
      READY,
      ["jobs", [JOB, PLAN_JOB]],
      call(1, "task.cancel", { jobId: "job-2" }),
      call(2, "task.cancel", { jobId: "job-of-another" }),
      call(3, "task.cancel", { jobId: "job-1" }),
    ],
  },
  {
    name: "a job missing from the list is asked for until its end is known",
    page: { ...TASKS, hold: ["findJob"] },
    steps: [
      READY,
      ["jobs", [JOB]],
      ["jobs", []],
      ["jobs", []],
      ["answer", { call: "findJob", answer: "unknown" }],
      ["answer", { call: "findJob", answer: { ...JOB, status: "succeeded" } }],
      ["jobs", []],
      ["jobs", []],
    ],
  },
  {
    name: "a job the core does not have any more has failed",
    page: { ...TASKS, hold: ["findJob"] },
    steps: [
      READY,
      ["jobs", [JOB]],
      ["jobs", []],
      ["answer", { call: "findJob", answer: "gone" }],
      ["jobs", []],
    ],
  },
  {
    name: "a job listed again meanwhile is told by the list",
    page: { ...TASKS, hold: ["findJob"] },
    steps: [
      READY,
      ["jobs", [JOB]],
      ["jobs", []],
      ["jobs", [JOB]],
      ["answer", { call: "findJob", answer: "gone" }],
      ["jobs", []],
      ["close"],
      ["answer", { call: "findJob", answer: "gone" }],
    ],
  },
  {
    name: "what the plugin stored is read and changed",
    page: { slot: "tab", file: null },
    steps: [
      READY,
      call(1, "kv.get", { key: "a" }),
      call(2, "kv.set", { key: "a", value: [1] }),
      call(3, "kv.list", { prefix: "a" }),
      call(4, "kv.list", {}),
      call(5, "kv.delete", { key: "a" }),
      call(6, "kv.set", { key: "a", value: { $text: 64 * 1024 } }),
      call(7, "kv.set", { key: "", value: 1 }),
      call(8, "kv.get", { key: "a", scope: "global" }),
    ],
  },
];
