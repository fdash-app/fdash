import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { Rest } from "./rest.ts";

/** What waits for the rest, by the order it went on in. */
function waiting(rest: Rest) {
  const gone: string[] = [];
  const wait = (name: string) => void rest.reached().then(() => gone.push(name));
  return { gone, wait };
}

describe("Rest", () => {
  beforeEach(() => void vi.useFakeTimers());
  afterEach(() => void vi.useRealTimers());

  it("is reached at once when nothing moves", async () => {
    const { gone, wait } = waiting(new Rest());
    wait("a");
    await vi.advanceTimersByTimeAsync(0);
    expect(gone).toEqual(["a"]);
  });

  it("is reached a moment after the last step", async () => {
    const rest = new Rest();
    const { gone, wait } = waiting(rest);
    rest.moved();
    wait("a");
    await vi.advanceTimersByTimeAsync(100);
    rest.moved();
    wait("b");
    await vi.advanceTimersByTimeAsync(100);
    expect(gone).toEqual([]);
    await vi.advanceTimersByTimeAsync(20);
    expect(gone).toEqual(["a", "b"]);
  });

  it("is waited for again with the next step", async () => {
    const rest = new Rest();
    const { gone, wait } = waiting(rest);
    rest.moved();
    await vi.advanceTimersByTimeAsync(120);
    rest.moved();
    wait("a");
    await vi.advanceTimersByTimeAsync(119);
    expect(gone).toEqual([]);
    await vi.advanceTimersByTimeAsync(1);
    expect(gone).toEqual(["a"]);
  });
});
