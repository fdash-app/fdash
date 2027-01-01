// @vitest-environment happy-dom
import { cleanup, fireEvent, render, screen, waitFor } from "@testing-library/react";
import { useState } from "react";
import { afterEach, describe, expect, it } from "vitest";
import { Button } from "./button.tsx";
import { Menu } from "./menu.tsx";
import { FILE_LIST_MARK, FOCUS_HOME_MARK } from "./menu-return.ts";
import { type InputDensity, UiRoot } from "./ui-root.tsx";

afterEach(cleanup);

const ITEMS = [{ id: "open", label: "Open" }];

/** Two lists as the panels have them (the second is the active one), a field and a menu's button. */
function Frame(props: { readonly input?: InputDensity; readonly withHome?: boolean }) {
  const [open, setOpen] = useState(false);
  const home = props.withHome === false ? {} : { [FOCUS_HOME_MARK]: "" };
  return (
    <UiRoot input={props.input ?? "fine"} theme="light">
      <input aria-label="Field" />
      <div role="listbox" aria-label="Left" tabIndex={0} {...{ [FILE_LIST_MARK]: "" }} />
      <div role="listbox" aria-label="Right" tabIndex={0} {...{ [FILE_LIST_MARK]: "" }} {...home} />
      <Button onClick={() => setOpen(true)}>Menu</Button>
      {open ? (
        <Menu label="Commands" items={ITEMS} onSelect={() => undefined} onClose={() => setOpen(false)} />
      ) : null}
    </UiRoot>
  );
}

const button = () => screen.getByRole("button", { name: "Menu" });
const list = (name: string) => screen.getByRole("listbox", { name, hidden: true });
const field = () => screen.getByRole("textbox", { name: "Field", hidden: true });

/** A click as a browser does it: the press starts, the button takes the focus, the click arrives. */
function clickMenuButton(): void {
  fireEvent.pointerDown(button());
  button().focus();
  fireEvent.click(button());
}

async function closeMenu(): Promise<void> {
  fireEvent.keyDown(await screen.findByRole("menuitem", { name: "Open" }), { key: "Escape" });
}

describe("the focus after a menu closes", () => {
  it("goes back to what had it before the press that opened the menu", async () => {
    render(<Frame />);
    field().focus();
    clickMenuButton();
    await closeMenu();
    await waitFor(() => expect(button().ownerDocument.activeElement).toBe(field()));
  });

  it("goes to the active panel's list when a list had it, whichever that was", async () => {
    render(<Frame />);
    list("Left").focus();
    clickMenuButton();
    await closeMenu();
    await waitFor(() => expect(button().ownerDocument.activeElement).toBe(list("Right")));
  });

  it("goes to the active panel's list when nothing had it", async () => {
    render(<Frame />);
    clickMenuButton();
    await closeMenu();
    await waitFor(() => expect(button().ownerDocument.activeElement).toBe(list("Right")));
  });

  it("does so after a sheet too", async () => {
    render(<Frame input="coarse" />);
    list("Right").focus();
    clickMenuButton();
    await closeMenu();
    await waitFor(() => expect(button().ownerDocument.activeElement).toBe(list("Right")));
  });

  it("stays with the button that opened the menu by a key", async () => {
    render(<Frame />);
    fireEvent.pointerDown(field());
    field().focus();
    button().focus();
    fireEvent.keyDown(button(), { key: "Enter" });
    fireEvent.click(button());
    await closeMenu();
    await waitFor(() => expect(button().ownerDocument.activeElement).toBe(button()));
  });
});
