// @vitest-environment happy-dom
import { afterEach, describe, expect, it, vi } from "vitest";
import { reloadPage, reloadPageAnyway } from "./page-reload.ts";

const hold = (event: Event) => event.preventDefault();

afterEach(() => {
  window.removeEventListener("beforeunload", hold);
  vi.restoreAllMocks();
});

/** Loads the page again as a browser does, and answers whether the page went. */
function goesWith(reload: () => void): boolean {
  let hasGone = false;
  vi.spyOn(window.location, "reload").mockImplementation(() => {
    hasGone = window.dispatchEvent(new Event("beforeunload", { cancelable: true }));
  });
  reload();
  return hasGone;
}

describe("loading the page again", () => {
  it("is held by an unsent text", () => {
    window.addEventListener("beforeunload", hold);
    expect(goesWith(reloadPage)).toBe(false);
  });

  it("is not held any more once the user wants it anyway, and only that time", () => {
    window.addEventListener("beforeunload", hold);
    expect(goesWith(reloadPageAnyway)).toBe(true);
    expect(goesWith(reloadPage)).toBe(false);
  });
});
