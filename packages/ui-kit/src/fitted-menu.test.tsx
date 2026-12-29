// @vitest-environment happy-dom
import { cleanup, fireEvent, render, screen } from "@testing-library/react";
import { afterEach, describe, expect, it, vi } from "vitest";
import { ClosablePanel } from "./closable-panel.tsx";
import { FittedMenu, type FittedMenuItem } from "./fitted-menu.tsx";
import { UiRoot } from "./ui-root.tsx";

afterEach(cleanup);

const item = (id: string, more: Partial<FittedMenuItem> = {}): FittedMenuItem => ({
  id,
  content: <button type="button">{id}</button>,
  menu: { label: id },
  ...more,
});

describe("FittedMenu", () => {
  const menu = (items: readonly FittedMenuItem[], shown: readonly number[], onMenuSelect = vi.fn()) => (
    <UiRoot theme="dark" input="fine">
      <FittedMenu items={items} moreLabel="More" onMenuSelect={onMenuSelect} fits={() => new Set(shown)} />
    </UiRoot>
  );
  const draw = (items: readonly FittedMenuItem[], shown: readonly number[], onMenuSelect = vi.fn()) => {
    render(menu(items, shown, onMenuSelect));
    return onMenuSelect;
  };
  const names = () =>
    screen.getAllByRole("button").map((button) => button.getAttribute("aria-label") ?? button.textContent);

  it("has its dots at the end, only when something is behind them", () => {
    const { rerender } = render(menu([item("Scan"), item("Clear")], [0, 1]));
    expect(names()).toEqual(["Scan", "Clear"]);
    rerender(menu([item("Scan"), item("Clear")], [0]));
    expect(names()).toEqual(["Scan", "More"]);
  });

  it("never shows what stands only behind the dots, and asks about the others alone", () => {
    const fits = vi.fn(() => new Set([0, 1]));
    render(
      <UiRoot theme="dark" input="fine">
        <FittedMenu
          items={[item("Sort", { show: "never" }), item("Scan"), item("Help", { show: "always" })]}
          moreLabel="More"
          onMenuSelect={vi.fn()}
          fits={fits}
        />
      </UiRoot>,
    );
    expect(names()).toEqual(["Scan", "Help", "More"]);
    expect(fits).toHaveBeenLastCalledWith(
      [expect.objectContaining({ stays: false }), expect.objectContaining({ stays: true })],
      expect.objectContaining({ hasMore: true }),
    );
  });

  it("has a line between two groups behind the dots, none before the first", () => {
    const items = [item("a", { group: 1 }), item("b", { group: 1 }), item("c", { group: 2 })];
    draw(items, []);
    fireEvent.click(screen.getByRole("button", { name: "More" }));
    expect(screen.getAllByRole("separator")).toHaveLength(1);
  });

  it("gives the focus to the dots when the item that has it goes there", () => {
    const items = [item("Clear"), item("Scan")];
    const { rerender } = render(menu(items, [0, 1]));
    screen.getByRole("button", { name: "Scan" }).focus();
    rerender(menu(items, [0]));
    expect(screen.getByRole("button", { name: "More" }).matches(":focus")).toBe(true);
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

  it("puts the focus on the dots for an item behind them, and never for one that shows", () => {
    const wanted = new Set(["Order"]);
    const draw = (shown: readonly number[]) => (
      <UiRoot theme="dark" input="fine">
        <FittedMenu
          items={[item("Scan"), item("Order")]}
          moreLabel="More"
          onMenuSelect={vi.fn()}
          fits={() => new Set(shown)}
          takesFocus={(id) => wanted.delete(id)}
        />
      </UiRoot>
    );
    const { rerender } = render(draw([0, 1]));
    expect(wanted.has("Order")).toBe(true);
    rerender(draw([0]));
    const dots = screen.getByRole("button", { name: "More" });
    expect(dots.ownerDocument.activeElement).toBe(dots);
  });
});

describe("ClosablePanel", () => {
  const draw = (isOpen: boolean, onClose = vi.fn()) => (
    <>
      <button type="button">Find</button>
      {isOpen ? (
        <ClosablePanel label="Search" closeLabel="Close" onClose={onClose}>
          <input aria-label="Words" />
        </ClosablePanel>
      ) : null}
    </>
  );

  it("gives the focus back to what opened it", () => {
    const { rerender } = render(draw(false));
    const opener = screen.getByRole("button", { name: "Find" });
    opener.focus();
    rerender(draw(true));
    expect(opener.matches(":focus")).toBe(true);
    screen.getByRole("textbox", { name: "Words" }).focus();
    rerender(draw(false));
    expect(opener.matches(":focus")).toBe(true);
  });

  it("leaves the focus where the user went meanwhile", () => {
    const { rerender } = render(draw(true));
    const other = screen.getByRole("button", { name: "Find" });
    other.focus();
    rerender(draw(false));
    expect(other.matches(":focus")).toBe(true);
  });

  it("closes with its button and with Escape", () => {
    const onClose = vi.fn();
    render(draw(true, onClose));
    fireEvent.click(screen.getByRole("button", { name: "Close" }));
    fireEvent.keyDown(screen.getByRole("textbox", { name: "Words" }), { key: "Escape" });
    expect(onClose).toHaveBeenCalledTimes(2);
  });
});
