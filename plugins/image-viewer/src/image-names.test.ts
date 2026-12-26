import { expect, it } from "vitest";
import manifest from "../manifest.json" with { type: "json" };
import { browserShows, IMAGE_EXTENSIONS } from "./image-names.ts";

it("lists the extensions the manifest opens the viewer for", () => {
  expect(manifest.contributes.viewers.map(({ extensions }) => extensions)).toEqual([IMAGE_EXTENSIONS]);
});

it("names images by extension, case-insensitively", () => {
  const names = ["a.webp", "b.AVIF", "c.heic", "IMG_1.HEIC", "d.svg", "a.JPG", ".gif"];
  expect(names.filter(browserShows)).toEqual(["a.webp", "b.AVIF", "d.svg", "a.JPG"]);
});
