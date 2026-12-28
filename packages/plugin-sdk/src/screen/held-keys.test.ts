import { describe, expect, it } from "vitest";
import { openScreen } from "../testing/open-screen.ts";
import { screen } from "./define-screen.ts";
import { ui } from "./ui.ts";

/** Counts what each of its shortcuts did. */
const counting = screen(() => {
  const did = { next: 0, mark: 0, step: 0, save: 0 };
  const count = (what: keyof typeof did) => () => {
    did[what] += 1;
  };
  return {
    view: () => [
      ui.text(JSON.stringify(did)),
      ui.button("Next", count("next"), { shortcut: "next", repeats: true, disabled: did.next === 3 }),
      ui.button("Mark", count("mark"), { shortcut: "mark" }),
    ],
    shortcuts: { step: { run: count("step"), repeats: true }, save: count("save") },
  };
});

describe("a held key", () => {
  it("counts once, and again only where the screen says so", async () => {
    const view = await openScreen(counting);
    for (const name of ["mark", "step", "save"]) await view.shortcut(name, { held: 2 });
    expect(JSON.parse(view.texts[0] ?? "")).toEqual({ next: 0, mark: 1, step: 3, save: 1 });
  });

  it("ends where its button is disabled", async () => {
    const view = await openScreen(counting);
    await view.shortcut("next", { held: 9 });
    expect(JSON.parse(view.texts[0] ?? "")).toMatchObject({ next: 3 });
  });

  it("must not repeat what asks first or is dangerous", async () => {
    const press = () => undefined;
    // @ts-expect-error: the types refuse it too.
    expect(() => ui.button("Delete", press, { repeats: true, confirm: "Sure?" })).toThrow("held key");
    // @ts-expect-error: the types refuse it too.
    expect(() => ui.button("Delete", press, { repeats: true, style: "danger" })).toThrow("held key");
    expect(() => ui.button("Delete", press, { repeats: false, style: "danger" })).not.toThrow();
  });
});
