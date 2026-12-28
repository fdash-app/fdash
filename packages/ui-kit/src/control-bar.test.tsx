// @vitest-environment happy-dom
import { cleanup, render, screen } from "@testing-library/react";
import { afterEach, expect, it } from "vitest";
import { ControlBar } from "./control-bar.tsx";

afterEach(cleanup);

it("takes a second line in a screen, and only one in the header of a tab", () => {
  const items = [{ id: "name", content: "Letter", takes: "text", letters: 6 } as const];
  const { rerender } = render(<ControlBar label="Tools" items={items} />);
  const classes = () => screen.getByRole("group", { name: "Tools" }).getAttribute("class")?.split(" ");
  expect(classes()).toContain("flex-wrap");
  rerender(<ControlBar label="Tools" items={items} place="header" />);
  expect(classes()).not.toContain("flex-wrap");
});
