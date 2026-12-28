import { randomUUID } from "node:crypto";
import {
  DEVICE_KIND_HEADER,
  REMEMBERED_MAX_BYTES,
  RememberedScreensSchema,
  ScreenUpdateSchema,
} from "@fdash-app/contracts";
import { describe, expect, it } from "vitest";
import { useTestedCore } from "../harness/core.ts";
import { EventClient } from "../harness/events.ts";
import { change, refusal } from "../harness/requests.ts";

const SCREEN = "/plugins/screens/screens/screens.echo";
const REMEMBERED = `${SCREEN}/remembered`;
const PHONE = { [DEVICE_KIND_HEADER]: "phone" };

/** What a screen remembers of how the user likes it (ADR-0060): kept by the core beside the settings and the store of the plugin. */
describe("what a described screen remembers", { timeout: 60_000 }, () => {
  const core = useTestedCore({ plugins: true });
  const NAMES = ["wrap", "size", "text", "more"];
  const remember = (values: unknown, headers = {}, names: readonly string[] = NAMES) =>
    change(core(), "PATCH", REMEMBERED, { values, names }, headers);
  const listed = async () =>
    RememberedScreensSchema.parse(await (await core().request("/plugins/screens/remembered")).json()).items;

  /** What the plugin is given when the screen opens. */
  const given = async (headers = {}, opening: object = {}) => {
    const events = await EventClient.welcomed(core());
    const session = randomUUID();
    const body = { session, opening: { locale: "en", ...opening } };
    expect((await change(core(), "POST", SCREEN, body, headers)).status).toBe(204);
    const { payload } = await events.next("screen.changed", (message) => message.payload.session === session);
    const [element] = ScreenUpdateSchema.parse(payload.update).elements ?? [];
    await change(core(), "DELETE", `${SCREEN}?session=${session}`);
    events.close();
    if (element?.type !== "text") throw new Error("The screen shows no text");
    return (JSON.parse(element.text) as { readonly opening: { readonly remembered?: unknown } }).opening
      .remembered;
  };

  it("comes with the opening, value by value the last one, and apart for the phone", async () => {
    expect(await given()).toBeUndefined();
    expect((await remember({ wrap: true, size: 14 })).status).toBe(204);
    expect((await remember({ size: 16 })).status).toBe(204);
    expect((await remember({ wrap: false }, PHONE)).status).toBe(204);
    expect(await given()).toEqual({ wrap: true, size: 16 });
    expect(await given(PHONE)).toEqual({ wrap: false });
    const items = [
      { screenId: "screens.echo", device: "computer" },
      { screenId: "screens.echo", device: "phone" },
    ];
    expect(await listed()).toEqual(items);

    expect((await change(core(), "DELETE", REMEMBERED, undefined, PHONE)).status).toBe(204);
    expect(await listed()).toEqual(items.slice(0, 1));
    expect((await change(core(), "DELETE", "/plugins/screens/remembered")).status).toBe(204);
    expect(await listed()).toEqual([]);
    expect(await given()).toBeUndefined();
    // Nothing to forget is no error.
    expect((await change(core(), "DELETE", REMEMBERED)).status).toBe(204);
  });

  it("is what the core stored, not what a page says of it", async () => {
    expect(await given({}, { remembered: { wrap: "made up" } })).toBeUndefined();
  });

  it("loses what the plugin has no name for any more", async () => {
    expect((await remember({ text: "x".repeat(REMEMBERED_MAX_BYTES / 2), size: 1 })).status).toBe(204);
    const now = { more: "x".repeat(REMEMBERED_MAX_BYTES / 2) };
    expect((await remember(now, {}, ["size", "more"])).status).toBe(204);
    expect(await given()).toEqual({ size: 1, ...now });
    expect((await change(core(), "DELETE", REMEMBERED)).status).toBe(204);
  });

  it("has a size, and belongs to a screen that there is", async () => {
    expect((await remember({ text: "x".repeat(REMEMBERED_MAX_BYTES / 2) })).status).toBe(204);
    await refusal(await remember({ more: "x".repeat(REMEMBERED_MAX_BYTES / 2) }), 400, "VALIDATION_ERROR");
    expect(Object.keys((await given()) as object)).toEqual(["text"]);
    await refusal(await remember({ "": 1 }), 400, "VALIDATION_ERROR");
    const other = "/plugins/screens/screens/screens.other/remembered";
    await refusal(await change(core(), "PATCH", other, { values: { a: 1 }, names: ["a"] }), 404, "NOT_FOUND");
    // A plugin that is not installed may have left something behind, so asking about one is no error.
    expect(await (await core().request("/plugins/missing/remembered")).json()).toEqual({ items: [] });
    expect((await change(core(), "DELETE", "/plugins/screens/remembered")).status).toBe(204);
  });
});
