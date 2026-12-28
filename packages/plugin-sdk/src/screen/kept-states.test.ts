import { describe, expect, it } from "vitest";
import { type Changed, KeptStates } from "./kept-states.ts";
import { state } from "./state.ts";

describe("KeptStates", () => {
  it("asks again for a value that was refused once another one was there in between", () => {
    const order = state("a");
    const kept = new KeptStates("remembered", undefined, 16_384);
    kept.begin({ order });
    const change = (to: string): Changed | undefined => {
      order.set(to);
      return kept.changed();
    };
    const refused = change("b");
    if (refused === undefined) throw new Error("Nothing goes out");
    expect(change("c")?.changes).toEqual({ order: "c" });
    kept.refuse(refused, "There is no room");
    expect(kept.changed()).toBeUndefined();
    kept.accept();
    expect(change("b")?.changes).toEqual({ order: "b" });
  });
});
