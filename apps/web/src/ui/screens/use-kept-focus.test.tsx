// @vitest-environment happy-dom
import { ClosablePanel, Modal } from "@fdash-app/ui-kit";
import { act, cleanup, screen, waitFor } from "@testing-library/react";
import { type ReactNode, useRef } from "react";
import { afterEach, expect, it } from "vitest";
import { renderWithApp } from "../../test-support/render.tsx";
import { useKeptFocus } from "./use-kept-focus.ts";

afterEach(cleanup);

function Place({ children }: { readonly children: ReactNode }) {
  const place = useRef<HTMLDivElement>(null);
  const keptFocus = useKeptFocus(place);
  return (
    // biome-ignore lint/a11y/useSemanticElements: as the place of a screen.
    <div ref={place} role="group" aria-label="Screen" tabIndex={-1} {...keptFocus}>
      {children}
    </div>
  );
}

const button = (name: string) => screen.getByRole("button", { name });
/** Also while a dialog hides it. */
const place = () => screen.getByRole("group", { name: "Screen", hidden: true });
const focused = () => place().ownerDocument.activeElement;

function show(first: ReactNode) {
  const { rerender } = renderWithApp(<Place>{first}</Place>);
  return (next: ReactNode) => rerender(<Place>{next}</Place>);
}

it("keeps the focus when what has it is disabled or goes away", () => {
  const next = (disabled: boolean) => (
    <input type="submit" value="Next" aria-label="Next" disabled={disabled} />
  );
  const draw = show(next(false));
  act(() => button("Next").focus());
  draw(next(true));
  expect(focused()).toBe(place());
  draw(next(false));
  act(() => button("Next").focus());
  draw(null);
  expect(focused()).toBe(place());
});

it("stays in the panel whose button goes away, which Escape closes from there", () => {
  const panel = (isBusy: boolean) => (
    <ClosablePanel label="Find" closeLabel="Close" onClose={() => undefined} takesFocusFrom={() => false}>
      <input aria-label="Text" />
      {isBusy ? <input type="submit" value="Stop" /> : null}
    </ClosablePanel>
  );
  const draw = show(panel(true));
  act(() => button("Stop").focus());
  draw(panel(false));
  expect(focused()).toBe(screen.getByRole("region", { name: "Find" }));
});

it("leaves who went elsewhere where they are", () => {
  const parts = (disabled: boolean) => (
    <>
      <input aria-label="One" disabled={disabled} />
      <input aria-label="Two" />
    </>
  );
  const draw = show(parts(false));
  const one = screen.getByRole("textbox", { name: "One" });
  act(() => one.focus());
  act(() => screen.getByRole("textbox", { name: "Two" }).focus());
  draw(parts(true));
  expect(focused()).toBe(screen.getByRole("textbox", { name: "Two" }));
  draw(parts(false));
  act(() => one.focus());
  // As a click beside everything does.
  act(() => one.blur());
  draw(parts(true));
  expect(focused()).toBe(one.ownerDocument.body);
});

it("stays in a dialog, and after it goes where the dialog gives it back, else around the screen", async () => {
  const parts = (at: { open?: boolean; done?: boolean; opener?: boolean }) => (
    <>
      {at.opener === false ? null : <input aria-label="Opener" />}
      {at.open === true ? (
        <Modal title="Sure?" onClose={() => undefined}>
          <input aria-label="In it" data-autofocus="" disabled={at.done === true} />
        </Modal>
      ) : null}
    </>
  );
  const draw = show(parts({}));
  const opener = screen.getByRole("textbox", { name: "Opener" });
  act(() => opener.focus());
  draw(parts({ open: true }));
  expect(focused()).toBe(screen.getByRole("textbox", { name: "In it" }));
  draw(parts({ open: true, done: true }));
  expect(focused()).toBe(screen.getByRole("dialog", { name: "Sure?" }));
  draw(parts({}));
  await waitFor(() => expect(focused()).toBe(opener));
  draw(parts({ open: true }));
  draw(parts({ opener: false }));
  await waitFor(() => expect(focused()).toBe(place()));
});
