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
 * Looks whether the markup of a file, whose every tag has a certain word, reached a document of the app as anything but text:
 * no function that reads markup was called with it, no attribute or title has it, nothing of it was loaded and no script ran.
 * The name of the file may have the word too: attributes, titles and addresses hold it as it is, and nothing reads it as markup.
 */
export class MarkupTraces {
  readonly #page: Page;
  readonly #word: string;
  readonly #name: string;
  readonly #requests: string[] = [];

  private constructor(page: Page, word: string, name: string) {
    this.#page = page;
    this.#word = word;
    this.#name = name;
    page.context().on("request", (request) => {
      // The app's own search for what a test typed into Find.
      if (new URL(request.url()).pathname.endsWith("/public/files/text/matches")) return;
      const url = decodeURIComponent(request.url());
      if (url.replaceAll(name, "").includes(word)) this.#requests.push(url);
    });
    page.context().on("dialog", (dialog) => {
      this.#requests.push(`dialog ${dialog.message()}`);
      void dialog.dismiss();
    });
  }

  /** Watches the page and the windows it opens for markup with this word in a file of this name; call before the page loads. */
  static async watch(page: Page, word: string, name: string): Promise<MarkupTraces> {
    await page.context().addInitScript(`(() => {
      const [word, name] = ${JSON.stringify([word, name])};
      const calls = (globalThis.__markupCalls = []);
      const note = (call, values) => {
        const given = values.map(String).join(" ");
        if ((call.startsWith("setAttribute") ? given.replaceAll(name, "") : given).includes(word)) calls.push(call + " " + given);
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
    return new MarkupTraces(page, word, name);
  }

  /** The markup is only characters, in the page or in a window it opened. */
  async expectNone(page = this.#page): Promise<void> {
    const traces = await page.evaluate<Traces>(`(() => {
      const [word, name] = ${JSON.stringify([this.#word, this.#name])};
      const hasWord = (text) => text.replaceAll(name, "").includes(word);
      const found = hasWord(document.title) ? ["the title of the document"] : [];
      for (const element of document.querySelectorAll("*")) {
        for (const attribute of element.attributes)
          if (hasWord(attribute.value)) found.push(element.localName + " " + attribute.name);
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
