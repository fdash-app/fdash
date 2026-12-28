// @vitest-environment happy-dom
import { cleanup, fireEvent, render, screen } from "@testing-library/react";
import { afterEach, describe, expect, it, vi } from "vitest";
import { ClosablePanel } from "./closable-panel.tsx";
import { FittedBar, type FittedBarItem } from "./fitted-bar.tsx";
import { UiRoot } from "./ui-root.tsx";

afterEach(cleanup);

const item = (id: string, more: Partial<FittedBarItem> = {}): FittedBarItem => ({
  id,
  content: <button type="button">{id}</button>,
  menu: { label: id },
  ...more,
});

describe("FittedBar", () => {
  const draw = (items: readonly FittedBarItem[], shown: readonly number[], onMenuSelect = vi.fn()) => {
    render(
      <UiRoot theme="dark" input="fine">
        <FittedBar
          label="Tools"
          items={items}
          menuLabel="More"
          onMenuSelect={onMenuSelect}
          fits={() => new Set(shown)}
        />
      </UiRoot>,
    );
    return onMenuSelect;
  };
  const names = () =>
    screen.getAllByRole("button").map((button) => button.getAttribute("aria-label") ?? button.textContent);

  it("has the menu where the first one to go stood, whatever follows it", () => {
    const items = [item("Scan"), item("Clear"), item("Sort"), item("space", { takes: "rest" }), item("Help")];
    draw(items, [0, 3, 4]);
    expect(names()).toEqual(["Scan", "More", "space", "Help"]);
    fireEvent.click(screen.getByRole("button", { name: "More" }));
    expect(screen.getAllByRole("menuitem").map(({ textContent }) => textContent)).toEqual(["Clear", "Sort"]);
  });

  it("gives the focus to the menu when the item that has it goes there", () => {
    const bar = (shown: readonly number[]) => (
      <UiRoot theme="dark" input="fine">
        <FittedBar
          label="Tools"
          items={[item("Clear"), item("Scan")]}
          menuLabel="More"
          onMenuSelect={vi.fn()}
          fits={() => new Set(shown)}
        />
      </UiRoot>
    );
    const { rerender } = render(bar([0, 1]));
    screen.getByRole("button", { name: "Clear" }).focus();
    // The menu stands in another place once more items are in it.
    for (const shown of [[1], []]) {
      rerender(bar(shown));
      expect(screen.getByRole("button", { name: "More" }).matches(":focus")).toBe(true);
    }
  });

  it("says in the menu what is on, and chooses in a submenu", () => {
    const languages = ["en", "cs"].map((id) => ({
      id,
      label: id,
      checked: id === "cs",
      oneOfSeveral: true,
    }));
    const onMenuSelect = draw(
      [
        item("Wrap", { menu: { label: "Wrap", checked: true } }),
        item("Language", { menu: { label: "Language", children: languages } }),
      ],
      [],
    );
    fireEvent.click(screen.getByRole("button", { name: "More" }));
    expect(screen.getByRole("menuitemcheckbox", { name: "Wrap" }).getAttribute("aria-checked")).toBe("true");
    fireEvent.click(screen.getByRole("menuitem", { name: "Language" }));
    const chosen = screen.getAllByRole("menuitemradio").map((one) => one.getAttribute("aria-checked"));
    expect(chosen).toEqual(["false", "true"]);
    fireEvent.click(screen.getByRole("menuitemradio", { name: "en" }));
    expect(onMenuSelect).toHaveBeenCalledExactlyOnceWith("en");
  });
});

describe("ClosablePanel", () => {
  const draw = (isOpen: boolean, takesFocus = true, onClose = vi.fn()) => (
    <>
      <button type="button">Find</button>
      {isOpen ? (
        <ClosablePanel label="Search" closeLabel="Close" onClose={onClose} takesFocusFrom={() => takesFocus}>
          <input aria-label="Words" data-autofocus="" />
        </ClosablePanel>
      ) : null}
    </>
  );

  it("takes the focus from what opened it, and gives it back", () => {
    const { rerender } = render(draw(false));
    const opener = screen.getByRole("button", { name: "Find" });
    opener.focus();
    rerender(draw(true));
    expect(screen.getByRole("textbox", { name: "Words" }).matches(":focus")).toBe(true);
    rerender(draw(false));
    expect(opener.matches(":focus")).toBe(true);
  });

  it("leaves the focus where the user is otherwise", () => {
    const { rerender } = render(draw(false));
    const opener = screen.getByRole("button", { name: "Find" });
    opener.focus();
    rerender(draw(true, false));
    expect(opener.matches(":focus")).toBe(true);
  });

  it("closes with its button and with Escape", () => {
    const onClose = vi.fn();
    render(draw(true, true, onClose));
    fireEvent.click(screen.getByRole("button", { name: "Close" }));
    fireEvent.keyDown(screen.getByRole("textbox", { name: "Words" }), { key: "Escape" });
    expect(onClose).toHaveBeenCalledTimes(2);
  });
});
