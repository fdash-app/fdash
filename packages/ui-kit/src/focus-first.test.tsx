// @vitest-environment happy-dom
import { cleanup, render, screen } from "@testing-library/react";
import type { ReactNode } from "react";
import { afterEach, describe, expect, it } from "vitest";
import { focusFirst } from "./focus-first.ts";

afterEach(cleanup);

/** Puts the focus into a view with this content. */
function focusIn(content: ReactNode): void {
  cleanup();
  render(
    // biome-ignore lint/a11y/useSemanticElements: stands for a whole screen, no group of fields.
    <div role="group" aria-label="View" tabIndex={-1}>
      {content}
    </div>,
  );
  focusFirst(screen.getByRole("group", { name: "View" }));
}
const hasFocus = (role: string, name: string) =>
  screen.getByRole(role, { name }) === screen.getByRole(role, { name }).ownerDocument.activeElement;

const off = (
  <button type="button" disabled>
    Previous
  </button>
);
const go = <button type="button">Delete</button>;

describe("focusFirst", () => {
  it("takes what asks for it, then a list, then the first control", () => {
    focusIn([go, <input key="b" aria-label="Find" data-autofocus />]);
    expect(hasFocus("textbox", "Find")).toBe(true);
    // biome-ignore lint/a11y/useSemanticElements: a list of fdash is no table.
    focusIn([go, <div key="b" role="grid" aria-label="Files" tabIndex={0} />]);
    expect(hasFocus("grid", "Files")).toBe(true);
    focusIn([go, <input key="b" aria-label="Find" />]);
    expect(hasFocus("button", "Delete")).toBe(true);
  });

  it("takes no button only because those before it are disabled, but the view", () => {
    focusIn([off, go]);
    expect(hasFocus("group", "View")).toBe(true);
    focusIn([off, <input key="b" aria-label="Find" />]);
    expect(hasFocus("textbox", "Find")).toBe(true);
    focusIn([<input key="b" aria-label="Find" disabled />, go]);
    expect(hasFocus("button", "Delete")).toBe(true);
    focusIn([
      <div key="b" inert>
        {off}
      </div>,
      go,
    ]);
    expect(hasFocus("button", "Delete")).toBe(true);
  });
});
