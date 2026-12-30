import { heldKeyTracker, KEY_PANEL_SELECTOR, TEXT_EDIT_SELECTOR } from "@fdash-app/ui-kit";
import type { KeyEventLike, Platform } from "@fdash-app/web-core";
import { WEB_PLATFORM } from "@fdash-app/web-core";
import { BrowserNavigationHistory } from "./browser-navigation-history.ts";
import { isWalked, walkButtons } from "./button-walk.ts";
import { connectFrame, themeTokens } from "./frame-channel.ts";
import { randomUuid } from "./random-uuid.ts";
import { CacheStorageSharedFiles } from "./shared-files.ts";
import { showTheme } from "./start-theme.ts";
import { onWindowSignal } from "./window-signals.ts";

const COARSE_POINTER = "(pointer: coarse)";
/** Deprecated, and the one name that every browser has; an iPad says it is a Mac. */
const APPLE = /^(?:Mac|iP)/;
const IDLE_AFTER_MS = 500;

/** Of the Network Information API, which not every browser has. */
interface BrowserConnection {
  readonly saveData?: boolean;
  readonly effectiveType?: string;
}
const SLOW_LINES: ReadonlySet<string> = new Set(["slow-2g", "2g", "3g"]);

/** `Platform` in a browser tab. */
/** The page's own title, kept by `showFolderInTitle`. */
let appTitle: string | undefined;

export const browserPlatform: Platform = {
  download(url) {
    const link = document.createElement("a");
    link.href = url;
    link.download = "";
    link.rel = "noopener";
    document.body.append(link);
    link.click();
    link.remove();
  },

  showFolderInTitle(folder) {
    // The app's own title is the page's (index.html), read once before the first change.
    appTitle ??= document.title;
    document.title = folder === "" ? appTitle : `${folder} - ${appTitle}`;
  },

  onKeyDown(listener) {
    const track = heldKeyTracker();
    let isHeld = false;
    // Capturing, so that it sees every key-down, also those another handler stops.
    const watch = (event: KeyboardEvent) => {
      isHeld = track(event);
    };
    const handle = (event: KeyboardEvent) => listener(toKeyEvent(event, isHeld));
    window.addEventListener("keydown", watch, true);
    window.addEventListener("keydown", handle);
    return () => {
      window.removeEventListener("keydown", watch, true);
      window.removeEventListener("keydown", handle);
    };
  },

  pickFiles() {
    return new Promise((resolve) => {
      const input = document.createElement("input");
      input.type = "file";
      input.multiple = true;
      input.addEventListener("change", () => resolve([...(input.files ?? [])]), { once: true });
      input.addEventListener("cancel", () => resolve([]), { once: true });
      input.click();
    });
  },

  sharedFiles: new CacheStorageSharedFiles(),

  vibrate(durationMs) {
    // Not every browser has it (desktop Safari, Firefox on desktop): then there is no feedback.
    if (typeof navigator.vibrate === "function") navigator.vibrate(durationMs);
  },

  onLeaving({ isUnsent, leave, comeBack }) {
    const ask = (event: BeforeUnloadEvent) => {
      if (isUnsent()) event.preventDefault();
    };
    const hide = () => {
      // What is typed into a cell counts when its field is left.
      leaveField();
      leave();
    };
    // "Back" shows a page that the browser kept.
    const show = (event: PageTransitionEvent) => {
      if (event.persisted) comeBack();
    };
    window.addEventListener("beforeunload", ask);
    window.addEventListener("pagehide", hide);
    window.addEventListener("pageshow", show);
    return () => {
      window.removeEventListener("beforeunload", ask);
      window.removeEventListener("pagehide", hide);
      window.removeEventListener("pageshow", show);
    };
  },

  coarsePointer() {
    return window.matchMedia(COARSE_POINTER).matches;
  },

  onCoarsePointerChange(listener) {
    const query = window.matchMedia(COARSE_POINTER);
    const handle = (event: MediaQueryListEvent) => listener(event.matches);
    query.addEventListener("change", handle);
    return () => query.removeEventListener("change", handle);
  },

  savesData() {
    // Not in every browser; one that does not know says nothing.
    const { connection } = navigator as { readonly connection?: BrowserConnection };
    return connection?.saveData === true || SLOW_LINES.has(connection?.effectiveType ?? "");
  },

  onIdle(act) {
    // Safari has no idle callback.
    if (typeof requestIdleCallback !== "function") {
      const timer = setTimeout(act, IDLE_AFTER_MS);
      return () => clearTimeout(timer);
    }
    const waiting = requestIdleCallback(act);
    return () => cancelIdleCallback(waiting);
  },

  deviceScreen() {
    const { width, height } = window.screen;
    return { touch: window.matchMedia(COARSE_POINTER).matches, width, height };
  },

  onDeviceScreenChange(listener) {
    const query = window.matchMedia(COARSE_POINTER);
    query.addEventListener("change", listener);
    // No event tells of another screen; the window gets another size with it.
    window.addEventListener("resize", listener);
    return () => {
      query.removeEventListener("change", listener);
      window.removeEventListener("resize", listener);
    };
  },

  walkButtons: (panel, leave) => walkButtons(document, panel, leave),

  onWindowSignal: (listener) => onWindowSignal(listener),

  history: new BrowserNavigationHistory(window),

  now: () => Date.now(),

  newId: () => randomUuid(),

  connectFrame,

  themeTokens,

  desktopVersion: undefined,
  info: WEB_PLATFORM,
  openItem: () => Promise.resolve({ ok: false, error: "unsupported" }),
  revealsInExplorer: false,

  // The browser draws its own window buttons (also over a PWA's window controls overlay).
  followTheme: () => undefined,

  showTheme: (theme) => showTheme(theme),

  async copyText(text) {
    try {
      await navigator.clipboard.writeText(text);
      return true;
    } catch {
      // No permission, an insecure context (plain HTTP on the LAN) or no clipboard at all.
      return false;
    }
  },
};

function toKeyEvent(event: KeyboardEvent, isHeld: boolean): KeyEventLike {
  return {
    code: event.code,
    key: event.key,
    ctrlKey: event.ctrlKey,
    altKey: event.altKey,
    shiftKey: event.shiftKey,
    metaKey: event.metaKey,
    altWrites: APPLE.test(navigator.platform),
    isComposing: event.isComposing,
    isHeld,
    defaultPrevented: event.defaultPrevented,
    focus: focusOf(event.target),
    preventDefault: () => event.preventDefault(),
  };
}

function focusOf(target: EventTarget | null): KeyEventLike["focus"] {
  if (!(target instanceof Element) || target === document.body) return "page";
  if (target.closest(KEY_PANEL_SELECTOR) !== null) return "panel";
  if (target.closest("dialog, [role=dialog], [role=alertdialog]") !== null) return "dialog";
  if (target.matches(TEXT_EDIT_SELECTOR)) return "edit";
  if (
    target instanceof HTMLInputElement ||
    target instanceof HTMLTextAreaElement ||
    (target as HTMLElement).isContentEditable
  ) {
    return "text";
  }
  // A text that fdash draws itself: its own keys are taken before.
  if (isWalked(target) || target.getAttribute("role") === "document") return "buttons";
  return target.closest("[role=listbox]") === null ? "control" : "list";
}

function leaveField(): void {
  if (document.activeElement instanceof HTMLElement) document.activeElement.blur();
}
