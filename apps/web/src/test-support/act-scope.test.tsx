// @vitest-environment happy-dom
import { act, cleanup, render, screen } from "@testing-library/react";
import { afterEach, expect, it } from "vitest";
import { leaveActScopes } from "./act-scope.ts";

afterEach(cleanup);

it("draws again after a test that ran out of time in the middle of an act", async () => {
  let goOn: () => void = () => undefined;
  const abandoned = act(
    () =>
      new Promise<void>((resolve) => {
        goOn = resolve;
      }),
  );
  const end = new Promise<void>((resolve) => void abandoned.then(resolve));
  // The next test begins its own, and the abandoned one ends first.
  await act(async () => {
    goOn();
    await end;
  });
  render(<h1>first</h1>);
  expect(screen.queryByRole("heading", { name: "first" })).toBeNull();

  await leaveActScopes();
  render(<h1>second</h1>);
  expect(screen.queryByRole("heading", { name: "second" })).not.toBeNull();
});
