import { describe, expect, it } from "vitest";
import { openScreen } from "../testing/open-screen.ts";
import { screen } from "./define-screen.ts";
import type { TextFieldOptions } from "./fields.ts";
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

  it("submits a field again only where it says so, and not while the time before is at work", async () => {
    const did = { found: 0, named: 0 };
    const count = (what: keyof typeof did) => () => {
      did[what] += 1;
    };
    const wait = () => new Promise<void>(() => undefined);
    const view = await openScreen(
      screen(() => () => [
        ui.text(`${did.found} ${did.named}`),
        ui
          .textField("Find", { onSubmit: count("found"), repeats: true })
          .value("")
          .onChange(wait),
        ui
          .textField("Name", { onSubmit: count("named") })
          .value("")
          .onChange(wait),
        ui
          .textField("Slow", {
            onSubmit: () => {
              did.found += 10;
              return wait();
            },
            repeats: true,
          })
          .value("")
          .onChange(wait),
      ]),
    );
    await view.submit("Find", { held: 2 });
    await view.submit("Name", { held: 2 });
    expect(view.texts[0]).toBe("3 1");
    await view.submit("Slow", { held: 2 });
    expect(view.texts[0]).toBe("13 1");
  });

  it("leaves the options of a field to be extended", async () => {
    interface Named extends TextFieldOptions {
      readonly label: string;
    }
    const named = ({ label, ...options }: Named) => ui.textField(label, options).value("");
    const view = await openScreen(
      screen(() => () => [named({ label: "Find", onSubmit: () => undefined }).onChange(() => undefined)]),
    );
    await view.submit("Find");
  });

  it("needs something to submit", async () => {
    // @ts-expect-error: the types refuse it too.
    const field = ui.textField("Find", { repeats: true }).value("");
    const view = openScreen(screen(() => () => [field.onChange(() => undefined)]));
    await expect(view).rejects.toThrow("`onSubmit`");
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
