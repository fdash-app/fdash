/** What web-core's rules answer for chosen inputs: the Rust layer's tests ask it the same (`shared/vectors.json`). */

import { imageVectors } from "./image-vectors.mjs";
import { pageVectors } from "./page-vectors.mjs";
import { textVectors } from "./text-vectors.mjs";

const NAMES = [
  "file2.txt",
  "file10.txt",
  "File1.txt",
  "file1.txt",
  "Žofie",
  "zebra",
  "Zebra",
  "Ábel",
  "abel",
  "cesta",
  "česta",
  "číslo",
  "chata",
  "hrad",
  ".bashrc",
  ".zz",
  "a-b",
  "a b",
  "a_b",
  "ab",
  "a.b",
  "001",
  "1",
  "01",
  "10",
  "9",
  "archive.tar.gz",
  "archive.zip",
  "README",
  "readme.md",
  "名前",
  "αβγ",
  "ß",
  "ss",
  "ẞ",
  "(1)",
  "[x]",
  "~tmp",
  "æ",
  "ae",
  "ø",
  "o",
  "C\u030Cesky",
  "Český",
];
const FOLDERS = new Set(["cesta", "Zebra", "10", "9", "名前"]);

const path = (...segments) => ({ rootId: "work", segments });

function rows() {
  return NAMES.map((name, index) => ({
    path: path(name),
    displayName: name,
    kind: FOLDERS.has(name) ? "directory" : "file",
    ...(FOLDERS.has(name) ? {} : { size: (index * 7919) % 5000 }),
    mtimeMs: ((index * 104_729) % 17) * 1000,
    isHidden: name.startsWith("."),
  }));
}

function sorting(core) {
  const collator = core.nameCollator("en");
  const entries = core.entryRows(rows());
  const cases = ["name", "ext", "size", "mtime"].flatMap((key) =>
    ["asc", "desc"].flatMap((dir) =>
      [false, true].map((showHidden) => ({
        key,
        dir,
        showHidden,
        names: core
          .viewEntries(entries, { sort: { key, dir }, showHidden, collator })
          .map((row) => row.displayName),
      })),
    ),
  );
  return { entries: rows(), cases };
}

const PRESSES = [
  ["KeyA", "a"],
  ["KeyA", "a", "Ctrl"],
  ["Digit8", "*", "Shift"],
  ["NumpadMultiply", "*"],
  ["Slash", "/"],
  ["NumpadDivide", "/"],
  ["Tab", "Tab"],
  ["Tab", "Tab", "Shift"],
  ["Tab", "Tab", "Ctrl"],
  ["Enter", "Enter"],
  ["NumpadEnter", "Enter"],
  ["Insert", "Insert"],
  ["Space", " "],
  ["Backspace", "Backspace"],
  ["F5", "F5"],
  ["F6", "F6"],
  ["F6", "F6", "Shift"],
  ["F3", "F3"],
  ["F10", "F10", "Shift"],
  ["Escape", "Escape"],
  ["ArrowUp", "ArrowUp"],
  ["ArrowDown", "ArrowDown", "Shift"],
  ["ArrowLeft", "ArrowLeft", "Alt"],
  ["Home", "Home"],
  ["Delete", "Delete"],
  ["KeyC", "c", "Ctrl"],
  ["KeyV", "v", "Ctrl"],
  ["KeyT", "t", "Alt"],
  ["Comma", ",", "Alt"],
  ["Period", ".", "Alt+Shift"],
  ["Digit3", "3", "Alt"],
  ["Digit3", "3"],
  ["KeyM", "M", "Shift"],
  ["Minus", "-"],
  ["ShiftLeft", "Shift"],
  ["KeyN", "n", "Ctrl+Alt"],
  ["BracketLeft", "/", "Shift"],
  ["KeyQ", "q", "Meta"],
  ["Digit2", "ě"],
];

function keys(core) {
  const keymap = core.buildKeymap(core.DEFAULT_DESKTOP_KEYMAP);
  return ["list", "text", "control", "dialog", "panel"].flatMap((focus) =>
    PRESSES.flatMap(([code, key, held = ""]) =>
      [true, false].map((enabled) => {
        const event = {
          code,
          key,
          ctrlKey: held.includes("Ctrl"),
          altKey: held.includes("Alt"),
          shiftKey: held.includes("Shift"),
          metaKey: held.includes("Meta"),
          isComposing: false,
          defaultPrevented: false,
          focus,
        };
        return { code, key, held, focus, enabled, action: core.keyPressAction(event, keymap, () => enabled) };
      }),
    ),
  );
}

const CHORDS = [
  "shift+ctrl+a",
  "Ctrl+Shift+A",
  "F5",
  "f5",
  "*",
  "/",
  "Alt+Comma",
  "Ctrl+Ctrl+A",
  "",
  "Meta+Q",
  "Foo",
  "ctrl + b",
  "Numpad5",
  "F25",
];

function titles(core) {
  const roots = [
    { path: { rootId: "work", segments: [] }, label: "work" },
    { path: { rootId: "media", segments: [] }, label: "media" },
  ];
  const strips = [
    [
      ["work", "src"],
      ["media", "music"],
    ],
    [
      ["work", "audio"],
      ["media", "a", "audio"],
    ],
    [
      ["media", "x", "a", "audio"],
      ["media", "x", "b", "audio"],
      ["work", "audio"],
    ],
    [["work"], ["media", "work"], null],
    [
      ["work", "a"],
      ["work", "a"],
    ],
  ];
  return strips.map((strip) => {
    const locations = strip.map((place) =>
      place === null ? null : { rootId: place[0], segments: place.slice(1) },
    );
    const tabs = locations.map((at, index) => core.createTab(`t${index}`, at, core.DEFAULT_TAB_DEFAULTS));
    return {
      locations,
      titles: core.tabTitles(tabs, { roots, rootsLabel: "Roots", viewers: [], pages: [] }),
    };
  });
}

/** Random walks of the workspace: after each action, what a user sees of it. */
function walks(core) {
  let seed = 42;
  const random = (below) => {
    seed = (Math.imul(seed, 1_103_515_245) + 12_345) >>> 0;
    return (seed >>> 8) % below;
  };
  const places = [
    null,
    path(),
    path("a"),
    path("a", "b"),
    path("a", "b", "c"),
    { rootId: "media", segments: ["m"] },
  ];
  const names = ["x", "y", "z", ".."];
  const make = (state, next) => {
    const tabs = core.allTabs(state).map((tab) => tab.id);
    const tabId = tabs[random(tabs.length)];
    const panel = random(2);
    const location = places[random(places.length)];
    const defaults = core.DEFAULT_TAB_DEFAULTS;
    const index = random(state.panels[panel].tabs.length + 1);
    const replacement = { id: `n${next}`, location: null, defaults };
    return [
      { type: "focusPanel", panel },
      { type: "openTab", panel, id: `t${next}`, location, defaults, background: random(2) === 0 },
      { type: "closeTab", tabId, ...(random(2) === 0 ? { replacement } : {}) },
      { type: "closeOtherTabs", tabId },
      { type: "duplicateTab", tabId, id: `t${next}` },
      { type: "moveTab", tabId, slot: { panel, index }, ...(random(2) === 0 ? { replacement } : {}) },
      { type: "activateTab", tabId },
      { type: "setLocked", tabId, locked: random(2) === 0 },
      { type: "swapPanels" },
      { type: "navigate", location, ...(random(3) === 0 ? { cursor: "x" } : {}) },
      { type: "navigate", location },
      { type: "back" },
      { type: "forward" },
      { type: "setCursor", name: names[random(names.length)] },
      {
        type: "select",
        names: [names[random(4)], names[random(4)]],
        mode: ["replace", "add", "toggle", "remove"][random(4)],
      },
      { type: "setSort", sort: { key: ["name", "size"][random(2)], dir: ["asc", "desc"][random(2)] } },
      { type: "setShowHidden", showHidden: random(2) === 0 },
    ][random(17)];
  };
  const folder = (tab) => {
    const data = core.folderData(tab);
    return {
      id: tab.id,
      locked: tab.locked,
      location: data.location,
      trail: data.trail,
      back: data.history.back.length,
      forward: data.history.forward.length,
      cursor: data.cursor,
      selection: [...data.selection].sort(),
      sort: data.sort,
      showHidden: data.showHidden,
    };
  };
  const seen = (state) => ({
    activePanel: state.activePanel,
    panels: state.panels.map((panel) => ({
      id: panel.id,
      activeTabId: panel.activeTabId,
      tabs: panel.tabs.map(folder),
    })),
  });
  return Array.from({ length: 6 }, () => {
    let state = core.createWorkspace({ panels: ["left", "right"], tabs: ["l", "r"] });
    const steps = [];
    for (let step = 0; step < 50; step += 1) {
      const action = make(state, step);
      state = core.workspaceReducer(state, action);
      steps.push({ action, state: seen(state) });
    }
    return steps;
  });
}

const SIZES = [
  0, 1, 999, 1023, 1024, 1536, 10_239, 10_240, 1_048_576, 1_572_864, 123_456_789, 5_000_000_000, 1.2e15,
];
const TIMES = [0, 1_766_700_000_000, 1_766_620_800_000, 1_735_689_600_000, -1000];

export async function vectors(core, load) {
  const { createFormatters } = await load("apps/web/src/features/panel/format.ts");
  const formats = createFormatters({ sizeFormat: "binary", dateFormat: "iso" }, "en-GB");
  const english = createFormatters({ sizeFormat: "binary", dateFormat: "locale" }, "en-GB");
  const dates = core.createDateFormat({ dateFormat: "iso", timeZone: "UTC" });
  const local = core.createDateFormat({ dateFormat: "locale", locale: "en-GB", timeZone: "UTC" });
  return {
    sorting: sorting(core),
    texts: await textVectors(load),
    images: await imageVectors(load),
    pages: await pageVectors(core, load),
    keys: keys(core),
    chords: CHORDS.map((text) => [text, core.canonicalChord(text)]),
    titles: titles(core),
    walks: walks(core),
    sizes: SIZES.map((bytes) => [bytes, formats.size(bytes)]),
    counts: [0, 12, 1234, 100_000, 1_234_567].map((count) => [count, english.count(count)]),
    dates: TIMES.map((ms) => [ms, dates.full(ms), local.full(ms)]),
  };
}
