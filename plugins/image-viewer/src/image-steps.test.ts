import { describe, expect, it, vi } from "vitest";
import { type Around, imageSteps, stepTo } from "./image-steps.ts";

const image = (name: string) => ({
  path: { rootId: "media", segments: ["photos", name] },
  displayName: name,
});
const [a, b, c, d] = [image("a.png"), image("b.png"), image("c.png"), image("d.png")];
const listed = (names: readonly string[]) =>
  names.map((name) => ({
    ...image(name),
    kind: "file" as const,
    mtimeMs: 0,
    isHidden: name.startsWith("."),
  }));

/** A page of an fdash that tells the images around one (`told`), or of an older one that only lists the folder. */
function pageOf(told: Around | undefined, ...parts: readonly (readonly string[])[]) {
  const neighbours = vi.fn(async () => told);
  const call = vi.fn(async (_method: string, { cursor = "0" }: { readonly cursor?: string }) => {
    const at = Number(cursor);
    const complete = at + 1 >= parts.length;
    return { entries: listed(parts[at] ?? []), complete, ...(complete ? {} : { cursor: String(at + 1) }) };
  });
  return { neighbours, call, steps: imageSteps({ neighbours, call } as never) };
}

describe("imageSteps", () => {
  it("takes what fdash tells and lists nothing itself", async () => {
    const told = { index: 1, count: 3, first: c, previous: c, next: a, last: a };
    const { steps, neighbours, call } = pageOf(told);
    expect(await steps(b)).toBe(told);
    expect(neighbours).toHaveBeenCalledWith(b.path);
    expect(call).not.toHaveBeenCalled();
  });

  it("lists the folder once by name on an fdash that does not tell them", async () => {
    const { steps, call } = pageOf(undefined, ["c.png", "notes.txt", ".x.png"], ["a.png", "b.png"]);
    expect(await steps(b)).toEqual({ index: 1, count: 3, first: a, previous: a, next: c, last: c });
    expect(await steps(c)).toMatchObject({ index: 2, previous: b, next: undefined });
    expect(call).toHaveBeenCalledTimes(2);
  });

  it("knows nothing when fdash refuses or the image is not in the folder", async () => {
    const refusing = pageOf(undefined);
    refusing.neighbours.mockRejectedValue(new Error("NOT_FOUND"));
    expect(await refusing.steps(a)).toBeUndefined();
    expect(await pageOf(undefined, ["a.png"]).steps(d)).toBeUndefined();
  });
});

describe("stepTo", () => {
  const around: Around = { index: 1, count: 4, first: a, previous: a, next: c, last: d };

  it("steps to the next, previous, first and last image and knows the way back", () => {
    expect(stepTo(around, b, 1)).toEqual({
      shown: c,
      around: { index: 2, count: 4, first: a, previous: b, last: d },
    });
    expect(stepTo(around, b, -1)).toEqual({
      shown: a,
      around: { index: 0, count: 4, first: a, next: b, last: d },
    });
    expect(stepTo(around, b, "first")).toMatchObject({ shown: a, around: { index: 0 } });
    expect(stepTo(around, b, "last")).toMatchObject({ shown: d, around: { index: 3 } });
  });

  it("stops at the ends", () => {
    const start: Around = { index: 0, count: 2, first: a, next: b, last: b };
    const end: Around = { index: 1, count: 2, first: a, previous: a, last: b };
    expect([stepTo(start, a, -1), stepTo(start, a, "first")]).toEqual([undefined, undefined]);
    expect([stepTo(end, b, 1), stepTo(end, b, "last")]).toEqual([undefined, undefined]);
  });
});
