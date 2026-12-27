import { describe, expect, it } from "vitest";
import { storedPictureUrl } from "./stored-picture.ts";

describe("a picture that a plugin stored", () => {
  it.each([
    "data:image/png;base64,AA==",
    "data:image/jpeg,AA",
    "data:image/jpg;base64,AA==",
    "data:image/webp;base64,AA==",
    "DATA:Image/PNG ; Charset=UTF-8;BASE64,AA==",
  ])("is drawn when it is made of pixels: %s", (value) => {
    expect(storedPictureUrl(value)).toBe(value);
  });

  it.each([
    "data:image/svg+xml,<svg/>",
    "data:image/svg+xml;base64,AA==",
    "data:IMAGE/SVG+XML;charset=utf-8,<svg/>",
    "data: image/svg+xml ;base64,AA==",
    "data:image/svg+xml;as=image/png,<svg/>",
    "data:image/png2;base64,AA==",
    "data:text/html,<p>",
    "data:;image/png,AA",
    "data:,image/png",
    "data:image/png",
    " data:image/png;base64,AA==",
    "https://example.org/a.png",
    "/api/v1/roots",
    "",
    undefined,
    null,
    7,
    { url: "data:image/png;base64,AA==" },
  ])("is missing otherwise: %j", (value) => {
    expect(storedPictureUrl(value)).toBeNull();
  });
});
