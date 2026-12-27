/** The row "Find" under the header, as the text viewer has it: its field, buttons and keys, and what is said about the search. */

import { type FramePage, showShortcut } from "@fdash-app/plugin-sdk/web";
import type { DocumentSearch } from "./document-search.ts";

/** How long after the last letter it is searched. */
const TYPED_MS = 200;

/** How long a search may take until it is said that it goes on, with a way to stop it. */
const LONG_MS = 300;

export interface PanelElements {
  readonly row: HTMLElement;
  readonly field: HTMLInputElement;
  /** Opens it. */
  readonly opener: HTMLButtonElement;
  readonly closer: HTMLElement;
  readonly previous: HTMLElement;
  readonly next: HTMLElement;
  readonly matchCase: HTMLButtonElement;
  readonly stop: HTMLElement;
  /** Says how it goes; a `role="status"`. */
  readonly outcome: HTMLElement;
}

export class SearchPanel {
  readonly #elements: PanelElements;
  readonly #toPages: () => void;
  #search: DocumentSearch | undefined;
  #matchCase = false;
  #typed: ReturnType<typeof setTimeout> | undefined;
  #long: ReturnType<typeof setTimeout> | undefined;
  /** Ends the search. */
  onClosed: () => void = () => undefined;

  /** To be made before `connect`, as fdash takes Escape from the page. `toPages` gives the focus back to them. */
  constructor(elements: PanelElements, toPages: () => void) {
    this.#elements = elements;
    this.#toPages = toPages;
    window.addEventListener("keydown", (event) => this.#key(event), true);
  }

  /** The document is there and can be searched. */
  bind(search: DocumentSearch, page: FramePage): void {
    this.#search = search;
    const { field, opener, closer, previous, next, matchCase, stop } = this.#elements;
    opener.hidden = false;
    opener.addEventListener("click", () => (this.#isOpen ? this.close() : this.open()));
    closer.addEventListener("click", () => this.close());
    previous.addEventListener("click", () => this.#find(true));
    next.addEventListener("click", () => this.#find(false));
    stop.addEventListener("click", () => search.stop());
    matchCase.addEventListener("click", () => this.#toggleCase());
    page.onShortcut("find", () => this.open());
    page.onShortcut("matchCase", () => this.#isOpen && this.#toggleCase());
    field.addEventListener("input", () => {
      this.#take();
      clearTimeout(this.#typed);
      this.#typed = setTimeout(() => this.#find(false), TYPED_MS);
    });
    field.addEventListener("keydown", (event) => {
      if (event.key !== "Enter" || event.isComposing) return;
      event.preventDefault();
      this.#find(event.shiftKey);
    });
  }

  /** The keys that the settings of fdash give its buttons. */
  showKeys(page: FramePage): void {
    showShortcut(page, this.#elements.opener, "find");
    showShortcut(page, this.#elements.matchCase, "matchCase");
  }

  get #isOpen(): boolean {
    return !this.#elements.row.hidden;
  }

  open(): void {
    const { row, field, opener } = this.#elements;
    row.hidden = false;
    opener.setAttribute("aria-expanded", "true");
    field.focus();
    field.select();
  }

  close(): void {
    const { row, opener } = this.#elements;
    row.hidden = true;
    opener.setAttribute("aria-expanded", "false");
    clearTimeout(this.#typed);
    this.onClosed();
    this.#toPages();
  }

  /** To be called when the search has something else to say. */
  show(): void {
    if (this.#search === undefined) return;
    const { stop, outcome: element } = this.#elements;
    const { isBusy, outcome } = this.#search;
    const said = isBusy && outcome === "" && !stop.hidden ? "Searching…" : outcome;
    if (element.textContent !== said) element.textContent = said;
    if (!isBusy) {
      clearTimeout(this.#long);
      this.#long = undefined;
      stop.hidden = true;
      return;
    }
    this.#long ??= setTimeout(() => {
      stop.hidden = false;
      this.show();
    }, LONG_MS);
  }

  #key(event: KeyboardEvent): void {
    if (!this.#isOpen) return;
    // In the row Tab goes through its controls; from the pages fdash takes it to the other panel.
    const isInRow = event.target instanceof Node && this.#elements.row.contains(event.target);
    if (event.key === "Tab" && !event.ctrlKey && !event.altKey && isInRow) event.stopImmediatePropagation();
    if (event.key !== "Escape") return;
    event.preventDefault();
    event.stopImmediatePropagation();
    this.close();
  }

  #toggleCase(): void {
    this.#matchCase = !this.#matchCase;
    this.#elements.matchCase.setAttribute("aria-pressed", String(this.#matchCase));
    this.#find(false);
  }

  /** What is typed is another query than the last one: what was found of that is forgotten. */
  #take(): void {
    const query = { query: this.#elements.field.value, matchCase: this.#matchCase };
    const last = this.#search?.query;
    if (query.query !== last?.query || query.matchCase !== last.matchCase) this.#search?.reset(query);
  }

  #find(back: boolean): void {
    clearTimeout(this.#typed);
    this.#take();
    void this.#search?.find(back);
  }
}
