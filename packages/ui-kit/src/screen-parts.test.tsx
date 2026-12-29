// @vitest-environment happy-dom
import { cleanup, fireEvent, render, screen } from "@testing-library/react";
import { afterEach, describe, expect, it, vi } from "vitest";
import { BackEntryProvider } from "./back-entry.tsx";
import { CardList } from "./card-list.tsx";
import { DetailsPane } from "./details-pane.tsx";
import { Notice } from "./notice.tsx";

afterEach(cleanup);

const isMarked = (element: HTMLElement) => element.getAttribute("aria-pressed") === "true";

describe("CardList", () => {
  const items = Array.from({ length: 10 }, (_, at) => ({
    id: String(at),
    title: `Card ${at}`,
    selected: at === 1,
  }));

  it("chooses a card, and says which one is chosen and by which digit", () => {
    const onSelect = vi.fn();
    render(<CardList label="Found" items={items} numbered onSelect={onSelect} />);
    const cards = screen.getAllByRole("button");
    expect(cards.map(isMarked).indexOf(true)).toBe(1);
    expect(cards.at(8)?.getAttribute("aria-keyshortcuts")).toBe("9");
    expect(cards.at(9)?.hasAttribute("aria-keyshortcuts")).toBe(false);
    fireEvent.click(cards[2] as HTMLElement);
    expect(onSelect).toHaveBeenCalledExactlyOnceWith("2");
  });

  it("chooses nothing while it is disabled", () => {
    const onSelect = vi.fn();
    render(<CardList label="Found" items={items} disabled onSelect={onSelect} />);
    fireEvent.click(screen.getAllByRole("button")[0] as HTMLElement);
    expect(onSelect).not.toHaveBeenCalled();
  });
});

describe("DetailsPane", () => {
  const both = (isCovering: boolean | undefined, onBack = vi.fn()) => (
    <>
      <button type="button">In the list</button>
      {isCovering === undefined ? null : (
        <DetailsPane
          title="Alien"
          covers={isCovering ? { backLabel: "Back", onBack, takesBack: true } : undefined}
        >
          <input aria-label="Year" />
        </DetailsPane>
      )}
    </>
  );

  it("takes the focus when it covers the list and gives it back", () => {
    const { rerender } = render(both(undefined));
    const before = screen.getByRole("button", { name: "In the list" });
    before.focus();
    rerender(both(true));
    expect(screen.getByRole("region", { name: "Alien" }).matches(":focus")).toBe(true);
    rerender(both(undefined));
    expect(before.matches(":focus")).toBe(true);
  });

  it("goes back with the button and with Escape", () => {
    const onBack = vi.fn();
    render(both(true, onBack));
    fireEvent.click(screen.getByRole("button", { name: "Back" }));
    fireEvent.keyDown(screen.getByRole("textbox", { name: "Year" }), { key: "Escape" });
    expect(onBack).toHaveBeenCalledTimes(2);
  });

  it("has an entry for the environment's Back only while it covers the list", () => {
    const [remove, onBack] = [vi.fn(), vi.fn()];
    const add = vi.fn((_onBack: () => void) => remove);
    const drawn = (isCovering: boolean) => (
      <BackEntryProvider addBackEntry={add}>{both(isCovering, onBack)}</BackEntryProvider>
    );
    const { rerender } = render(drawn(false));
    expect(add).not.toHaveBeenCalled();
    rerender(drawn(true));
    rerender(drawn(true));
    expect(add).toHaveBeenCalledTimes(1);
    add.mock.calls[0]?.[0]();
    expect(onBack).toHaveBeenCalledTimes(1);
    rerender(drawn(false));
    expect(remove).toHaveBeenCalledTimes(1);
  });

  it("leaves the focus alone beside the list, and has no way back", () => {
    const { rerender } = render(both(undefined));
    screen.getByRole("button", { name: "In the list" }).focus();
    rerender(both(false));
    expect(screen.getByRole("button", { name: "In the list" }).matches(":focus")).toBe(true);
    expect(screen.queryByRole("button", { name: "Back" })).toBeNull();
  });
});

describe("Notice", () => {
  it("is read out at once only when something failed", () => {
    render(<Notice tone={{ kind: "warning", label: "Warning" }} text="Two files have no year" />);
    expect(screen.getByRole("status").textContent).toContain("Two files have no year");
    cleanup();
    render(<Notice tone={{ kind: "error", label: "Error" }} text="It did not work" />);
    expect(screen.getByRole("alert").textContent).toContain("It did not work");
  });
});
