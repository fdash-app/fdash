import { expect, type Locator, type Page } from "@playwright/test";

/** What a document would show of markup that was taken for more than characters. */
interface Traces {
  /** Calls that read markup or set an attribute, with the word in what they were given. */
  readonly calls: readonly string[];
  /** Attributes and titles with the word, and elements that only the markup has. */
  readonly found: readonly string[];
  /** Whether a script of the markup ran. */
  readonly hasRun: boolean;
}

/**
 * Looks whether the markup of a file, whose every tag has a certain word, reached the app's document as anything but text:
 * no function that reads markup was called with it, no attribute or title has it, nothing of it was loaded and no script ran.
 */
export class MarkupTraces {
  readonly #page: Page;
  readonly #word: string;
  readonly #requests: string[] = [];

  private constructor(page: Page, word: string) {
    this.#page = page;
    this.#word = word;
    page.on("request", (request) => {
      if (request.url().includes(word)) this.#requests.push(request.url());
    });
    page.on("dialog", (dialog) => {
      this.#requests.push(`dialog ${dialog.message()}`);
      void dialog.dismiss();
    });
  }

  /** Watches the page for markup with this word; call before the page loads. */
  static async watch(page: Page, word: string): Promise<MarkupTraces> {
    await page.addInitScript(`(() => {
      const word = ${JSON.stringify(word)};
      const calls = (globalThis.__markupCalls = []);
      const note = (name, values) => {
        if (values.some((value) => String(value).includes(word))) calls.push(name + " " + values.map(String).join(" "));
      };
      const watchCall = (owner, name) => {
        const own = owner[name];
        owner[name] = function (...values) { note(name, values); return own.apply(this, values); };
      };
      const watchValue = (owner, name) => {
        const own = Object.getOwnPropertyDescriptor(owner, name);
        Object.defineProperty(owner, name, { ...own, set(value) { note(name, [value]); own.set.call(this, value); } });
      };
      for (const name of ["setAttribute", "setAttributeNS", "insertAdjacentHTML", "setHTMLUnsafe"]) watchCall(Element.prototype, name);
      for (const name of ["innerHTML", "outerHTML"]) watchValue(Element.prototype, name);
      for (const name of ["write", "writeln"]) watchCall(Document.prototype, name);
      watchCall(Range.prototype, "createContextualFragment");
      watchCall(DOMParser.prototype, "parseFromString");
    })()`);
    return new MarkupTraces(page, word);
  }

  /** The markup is only characters. */
  async expectNone(): Promise<void> {
    const traces = await this.#page.evaluate<Traces>(`(() => {
      const word = ${JSON.stringify(this.#word)};
      const found = document.title.includes(word) ? ["the title of the document"] : [];
      for (const element of document.querySelectorAll("*")) {
        for (const { name, value } of element.attributes)
          if (value.includes(word)) found.push(element.localName + " " + name);
        if (element.localName !== "script" && element.localName !== "style") continue;
        if (element.textContent.includes(word)) found.push(element.localName);
      }
      return { calls: globalThis.__markupCalls, found, hasRun: globalThis[word] !== undefined };
    })()`);
    expect(traces).toEqual({ calls: [], found: [], hasRun: false });
    expect(this.#requests, "what the markup loaded").toEqual([]);
  }

  /** No element in this part of the page is of a kind that the markup opens. */
  async expectNoElementOf(part: Locator, markup: string): Promise<void> {
    const kinds = await part.evaluate(
      (element: { querySelectorAll(all: string): Iterable<{ readonly localName: string }> }) => [
        ...new Set([...element.querySelectorAll("*")].map(({ localName }) => localName)),
      ],
    );
    expect(kinds.filter((kind) => markup.includes(`<${kind}`))).toEqual([]);
  }
}
