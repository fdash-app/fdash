import { describe, expect, it } from "vitest";
import { type Decodable, decoded } from "./decoded.ts";

const rejecting = (complete: boolean, naturalWidth: number): Decodable => ({
  complete,
  naturalWidth,
  decode: () => Promise.reject(new Error("Decoding error.")),
});

describe("decoded", () => {
  it("takes a picture that loaded with a size, whatever decode() says", async () => {
    await expect(decoded(rejecting(true, 40))).resolves.toBeUndefined();
  });

  it("refuses a broken file, which has no size, and one that is not loaded", async () => {
    await expect(decoded(rejecting(true, 0))).rejects.toThrow("Decoding error.");
    await expect(decoded(rejecting(false, 40))).rejects.toThrow("Decoding error.");
  });
});
