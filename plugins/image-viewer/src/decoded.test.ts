import { describe, expect, it } from "vitest";
import { type Decodable, decoded } from "./decoded.ts";

const refuse = () => Promise.reject(new Error("Decoding error."));
const accept = () => Promise.resolve();
const never = () => new Promise<void>(() => undefined);

/** An image element as far as `decoded` sees it; `dispatchEvent` plays the browser. */
function picture(state: { complete: boolean; width: number; height?: number; decode: () => Promise<void> }) {
  const { complete, width, height = width, decode } = state;
  const image = { complete, naturalWidth: width, naturalHeight: height, decode };
  return Object.assign(new EventTarget(), image) satisfies Decodable;
}

/** A wait the test ends. */
function timer() {
  let started = 0;
  let end: () => void = () => undefined;
  const over = new Promise<void>((resolve) => {
    end = resolve;
  });
  const wait = () => {
    started += 1;
    return over;
  };
  return { wait, end: () => end(), started: () => started };
}

const turn = () => new Promise<void>((resolve) => setImmediate(resolve));

describe("decoded", () => {
  it("takes a picture that loaded with a size, whatever decode() says", async () => {
    await expect(
      decoded(picture({ complete: true, width: 40, decode: refuse }), never),
    ).resolves.toBeUndefined();
  });

  it("refuses a broken file, which has no size, and one that is not loaded", async () => {
    const broken = picture({ complete: true, width: 0, decode: refuse });
    await expect(decoded(broken, never)).rejects.toThrow("Decoding error.");
    const unloaded = picture({ complete: false, width: 40, decode: refuse });
    await expect(decoded(unloaded, never)).rejects.toThrow("Decoding error.");
  });

  it("refuses a picture without a width or a height, although it decodes", async () => {
    for (const [width, height] of [
      [0, 0],
      [40, 0],
      [0, 40],
    ] as const) {
      const empty = picture({ complete: true, width, height, decode: accept });
      await expect(decoded(empty, never)).rejects.toThrow("no size");
    }
  });

  it("goes by the size when decode() does not answer, some time after the picture loaded", async () => {
    const image = picture({ complete: false, width: 2, decode: never });
    const { wait, end, started } = timer();
    let settled = false;
    const done = decoded(image, wait).then(() => {
      settled = true;
    });
    await turn();
    expect(started()).toBe(0);
    image.dispatchEvent(new Event("load"));
    await turn();
    expect([started(), settled]).toEqual([1, false]);
    end();
    await done;
    expect(settled).toBe(true);
  });

  it("starts that time at once for a picture that is there already", async () => {
    await expect(
      decoded(picture({ complete: true, width: 2, decode: never }), accept),
    ).resolves.toBeUndefined();
  });

  it("refuses a picture that does not load when decode() does not answer", async () => {
    const image = picture({ complete: false, width: 0, decode: never });
    const done = decoded(image, never);
    image.dispatchEvent(new Event("error"));
    await expect(done).rejects.toThrow("did not load");
  });
});
