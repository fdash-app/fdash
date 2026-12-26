import { expect, it } from "vitest";
import { utf8Length } from "./utf8-length.ts";

it("counts the bytes of a text in UTF-8, three for half a pair", () => {
  expect(["", "a", "é", "€", "😀", "\ud83d", "a\ude00é"].map(utf8Length)).toEqual([0, 1, 2, 3, 4, 3, 6]);
});
