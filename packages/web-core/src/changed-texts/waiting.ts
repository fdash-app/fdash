/** Those who wait to hear whether something was done. */
export class Waiting {
  #heard: ((isDone: boolean) => void)[] = [];

  wait(): Promise<boolean> {
    return new Promise((resolve) => {
      this.#heard.push(resolve);
    });
  }

  answer(isDone: boolean): void {
    for (const hear of this.#heard.splice(0)) hear(isDone);
  }
}
