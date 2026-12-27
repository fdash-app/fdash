import { randomUUID } from "node:crypto";
import {
  DEVICE_KIND_HEADER,
  PluginSettingsResponseSchema,
  revisionTag,
  ScreenUpdateSchema,
} from "@fdash-app/contracts";
import { describe, expect, it } from "vitest";
import { useTestedCore } from "../harness/core.ts";
import { EventClient } from "../harness/events.ts";
import { addPlugin } from "../harness/plugins.ts";
import { change } from "../harness/requests.ts";

/** The plugin `screens` of the suite and its counterpart in Rust, each with settings. */
const SAVERS = [
  ["JavaScript", "js", "js-saver"],
  ["WebAssembly", "wasm", "wasm-saver"],
] as const;

describe.each(SAVERS)("the settings a screen in %s saves", { timeout: 60_000 }, (_language, runtime, id) => {
  const core = useTestedCore({
    plugins: true,
    prepare: ({ plugins }) =>
      addPlugin(plugins, id, runtime, {
        ...{ commands: [], uses: ["screens"], screens: ["echo"] },
        ...(runtime === "js" ? { code: "tooling/conformance/plugins/screens/server.js" } : {}),
        settings: {
          size: { type: "integer", default: 1, maximum: 9 },
          wrap: { type: "boolean", default: true },
          key: { type: "string", secret: true },
        },
      }),
  });
  const settings = `/plugins/${id}/settings`;
  const stored = async () =>
    PluginSettingsResponseSchema.parse(await (await core().request(settings)).json());

  /** Opens the screen on a device; `save` answers what the screen heard. */
  const opened = async (events: EventClient, device: string | undefined) => {
    const screen = `/plugins/${id}/screens/${id}.echo`;
    const session = randomUUID();
    const opening = { locale: "en" };
    expect(
      (
        await change(
          core(),
          "POST",
          screen,
          { session, opening },
          device === undefined ? {} : { [DEVICE_KIND_HEADER]: device },
        )
      ).status,
    ).toBe(204);
    // It takes what it is told only once it shows something.
    await events.next("screen.changed", ({ payload }) => payload.session === session);
    let n = 0;
    return async (values: object) => {
      n += 1;
      const message = { n, type: "change", id: "save", seen: 1, value: JSON.stringify(values) };
      const said = await change(core(), "POST", `${screen}/messages`, { session, messages: [message] });
      expect(said.status).toBe(204);
      const answered = n;
      const { payload } = await events.next("screen.changed", ({ payload: { session: of, update } }) => {
        const told = ScreenUpdateSchema.safeParse(update).data;
        return of === session && told?.answers === answered && told.elements?.[0]?.id === "settings";
      });
      const [element] = ScreenUpdateSchema.parse(payload.update).elements ?? [];
      if (element?.type !== "text") throw new Error("The screen tells no settings");
      return JSON.parse(element.text) as unknown;
    };
  };

  it("hold on its device, with the defaults of the others, and every client hears of them", async () => {
    const events = await EventClient.welcomed(core());
    const [computer, phone] = [await opened(events, undefined), await opened(events, "phone")];
    // All of them named, as after reading them: only what is new is saved.
    expect(await computer({ size: 5, wrap: true })).toEqual({ size: 5, wrap: true });
    await events.next("plugin.settings.changed", ({ payload }) => payload.pluginId === id);
    expect(await phone({ size: 6 })).toEqual({ size: 6, wrap: true });
    expect(await stored()).toMatchObject({ revision: 2, values: { size: 5 }, sets: { phone: { size: 6 } } });
    expect((await stored()).values).toEqual({ size: 5 });
    expect(await computer({ size: 5 })).toEqual({ size: 5, wrap: true });
    expect((await stored()).revision).toBe(2);
    events.close();
  });

  it("are refused where the page of the settings would refuse them, and when they are secret", async () => {
    const events = await EventClient.welcomed(core());
    const { revision } = await stored();
    await change(
      core(),
      "PATCH",
      settings,
      { values: { key: "s3cret" } },
      { "if-match": revisionTag(revision) },
    );
    const save = await opened(events, undefined);
    // Its own code reads the secret, as before.
    expect(await save({})).toMatchObject({ key: "s3cret" });
    const refused = [
      [{ size: 10 }, "'size': At most 9"],
      [{ sise: 1 }, "'sise': Unknown field"],
      [{ wrap: null }, "'wrap': Yes or no is expected"],
      [{ size: 2, key: "x" }, "'key': A plugin cannot change a secret"],
    ] as const;
    const before = await stored();
    for (const [values, message] of refused)
      expect(await save(values)).toEqual({ refused: "invalidInput", message });
    expect(await stored()).toEqual(before);
    events.close();
  });

  it("stay when two screens save at once", async () => {
    const events = await EventClient.welcomed(core());
    const [one, other] = [await opened(events, undefined), await opened(events, undefined)];
    for (const size of [2, 3, 4, 5]) await Promise.all([one({ size }), other({ wrap: size % 2 === 0 })]);
    expect((await stored()).values).toMatchObject({ size: 5, wrap: false });
    events.close();
  });
});
