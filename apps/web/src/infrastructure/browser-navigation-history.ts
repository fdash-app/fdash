import { type NavigationHistory, type NavigationHistoryEntry, PATH_PARAM } from "@fdash-app/web-core";

/** The parts of `window` the history uses (a fake in tests). */
export interface HistoryWindow {
  readonly history: Pick<History, "pushState" | "replaceState" | "go" | "state">;
  readonly location: Pick<Location, "pathname" | "search" | "hash">;
  addEventListener(type: "popstate", listener: (event: PopStateEvent) => void): void;
  addEventListener(
    type: "beforeunload" | "keydown" | "pointerdown",
    listener: () => void,
    options?: { readonly capture: boolean },
  ): void;
  removeEventListener(type: "popstate", listener: (event: PopStateEvent) => void): void;
}

/**
 * `NavigationHistory` over the browser's History API: entries are `pushState` and `replaceState`
 * calls on the page's own origin, moves are `history.go`, and `popstate` reports every move (the
 * Back and Forward buttons, mouse buttons, a phone's system back).
 *
 * A `history.go` cancels a page load that is under way, so an address opened in the instant in which a dialog closes would not
 * open. Once the page is about to go, a move waits. It is over with the page; or the page stays ("Stay on the page", a load that
 * failed), and what the user does next, a key, a press or Back, finds it done.
 */
export class BrowserNavigationHistory implements NavigationHistory {
  readonly loadId: string;
  readonly #window: HistoryWindow;
  #isLeaving = false;
  /** The move that waits, 0 for none. */
  #held = 0;

  constructor(window: HistoryWindow, loadId: string = newLoadId()) {
    this.#window = window;
    this.loadId = loadId;
    window.addEventListener("beforeunload", () => {
      this.#isLeaving = true;
    });
    // Before anybody else hears of it. Without a held move the load may go on: the key may be the one that closes a dialog.
    const goHeld = () => {
      if (this.#held !== 0) window.history.go(this.#takeHeld());
    };
    for (const next of ["keydown", "pointerdown"] as const)
      window.addEventListener(next, goHeld, { capture: true });
  }

  current(): NavigationHistoryEntry {
    return { address: this.#address(), state: this.#window.history.state };
  }

  push(address: string, state: unknown): void {
    this.#window.history.pushState(state, "", address);
  }

  replace(address: string, state: unknown): void {
    // Other query parameters (a share the app still has to take) and the fragment stay with the
    // entry; only the folder parameter is the timeline's. The strings are joined as they are, so
    // the folder's encoding is never rewritten by a URL serialiser.
    const { search, hash } = this.#window.location;
    const [page = "/", query = ""] = address.split("?", 2);
    const own = pairs(query);
    // The folder parameter is the timeline's even when the address has none (the roots overview).
    const taken = new Set([PATH_PARAM, ...own.map(keyOf)]);
    const others = pairs(search.replace(/^\?/, "")).filter((pair) => !taken.has(keyOf(pair)));
    const joined = [...own, ...others].join("&");
    this.#window.history.replaceState(state, "", `${page}${joined === "" ? "" : `?${joined}`}${hash}`);
  }

  /** The address of the entry shown: the page and its query (`/?path=/media/Deep`). */
  #address(): string {
    return `${this.#window.location.pathname}${this.#window.location.search}`;
  }

  go(delta: number): void {
    if (this.#isLeaving) this.#held += delta;
    else this.#window.history.go(delta);
  }

  /** The page stays: moves are done again, and the one that waited is for the caller to do. */
  #takeHeld(): number {
    const held = this.#held;
    this.#isLeaving = false;
    this.#held = 0;
    return held;
  }

  onPop(listener: (entry: NavigationHistoryEntry) => void): () => void {
    const handle = (event: PopStateEvent) => {
      const held = this.#takeHeld();
      listener({ address: this.#address(), state: event.state });
      // The listener takes this move of the user for the held one, and adds the entries that waited for it. The user's
      // own move is still to be done, over those.
      if (held !== 0) this.#window.history.go(held);
    };
    this.#window.addEventListener("popstate", handle);
    return () => this.#window.removeEventListener("popstate", handle);
  }
}

/** An id for this page load; it only has to differ from earlier loads of the same history. */
function newLoadId(): string {
  return `${Date.now().toString(36)}-${Math.random().toString(36).slice(2)}`;
}

function pairs(query: string): string[] {
  return query.split("&").filter((pair) => pair !== "");
}

function keyOf(pair: string): string {
  return pair.split("=", 1)[0] ?? "";
}
