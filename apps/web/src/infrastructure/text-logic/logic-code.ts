/** The code of a WebAssembly module of the text logic: fetched with the first text that needs it and compiled once. */
export class LogicCode {
  readonly #url: URL;
  #compiled: Promise<WebAssembly.Module> | undefined;

  constructor(url: URL) {
    this.#url = url;
  }

  #compile(): Promise<WebAssembly.Module> {
    this.#compiled ??= WebAssembly.compileStreaming(fetch(this.#url)).catch((error: unknown) => {
      this.#compiled = undefined;
      throw error;
    });
    return this.#compiled;
  }

  /** Fetches and compiles it, for a text that will be opened soon. */
  prepare(): void {
    this.#compile().catch(() => undefined);
  }

  /** A new instance with a memory of its own. */
  async instantiate(): Promise<WebAssembly.Instance> {
    return WebAssembly.instantiate(await this.#compile());
  }
}
