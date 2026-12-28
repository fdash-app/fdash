import { describe, expect, it } from "vitest";
import { compareShapes } from "./compare-shapes.ts";
import { type CurrentApi, problemsOf } from "./judge.ts";
import { pluginApi } from "./plugin-api.ts";
import type { JsonSchema } from "./shape.ts";
import { raised } from "./versions.ts";

interface Element extends JsonSchema {
  readonly properties: Record<string, JsonSchema>;
  readonly required: readonly string[];
}

/** The elements of described screens in a shape, by their type. */
function elementsOf({ shape }: CurrentApi): ReadonlyMap<string, Element> {
  const union = shape.types.ScreenElement;
  const options = (union?.oneOf ?? union?.anyOf) as readonly JsonSchema[];
  const all = options.map((option) => {
    const name = namedType(option);
    return (name === undefined ? option : shape.types[name]) as Element;
  });
  return new Map(all.map((element) => [String(element.properties.type?.const), element]));
}

/** The name of the type that an element stands in when it is not written out in the union. */
const namedType = ({ $ref }: JsonSchema) =>
  typeof $ref === "string" ? $ref.replace("#/types/", "") : undefined;

/** What a plugin built for the version before notices (docs/adr/0048). */
describe("an element of a described screen", async () => {
  const api = await pluginApi();
  /** The API after `change`, which gets an element that it may change in place. */
  const changed = (type: string, change: (element: Element) => void): CurrentApi => {
    const shape = structuredClone(api.shape);
    const after = { ...api, shape };
    const element = elementsOf(after).get(type);
    if (element === undefined) throw new Error(`No element '${type}'`);
    change(element);
    return after;
  };
  const breaking = (after: CurrentApi) =>
    compareShapes(api.shape, after.shape)
      .filter(({ kind }) => kind === "breaking")
      .map(({ text }) => text);
  const fields = [...elementsOf(api)].flatMap(([type, { properties, required }]) =>
    Object.keys(properties)
      .filter((name) => name !== "type")
      .map((name) => ({ type, name, required: required.includes(name) })),
  );
  /** Where a change is reported: a type with a name of its own is named itself. */
  const at = (type: string, name: string) => {
    const element = elementsOf(api).get(type);
    const own = Object.entries(api.shape.types).find(([, schema]) => schema === element)?.[0];
    return own === undefined
      ? `ScreenElement (fdash takes it) 'type: ${type}'.${name}`
      : `${own} (fdash takes it).${name}`;
  };

  it("breaks where a field is gone, whichever it is", () => {
    expect(fields.length).toBeGreaterThan(50);
    for (const { type, name } of fields) {
      const after = changed(type, (element) => {
        delete element.properties[name];
        Object.assign(element, { required: element.required.filter((each) => each !== name) });
      });
      expect(breaking(after)).toEqual([`${at(type, name)}: the field is gone`]);
    }
  });

  it("breaks where a field must be there now, whichever it is", () => {
    for (const { type, name } of fields.filter(({ required }) => !required)) {
      const after = changed(type, (element) => {
        Object.assign(element, { required: [...element.required, name] });
      });
      // One with a single value, such as `busy: true`, would name the element then, so the whole element counts as gone.
      const isFixed = "const" in (elementsOf(api).get(type)?.properties[name] ?? {});
      const gone = `ScreenElement (fdash takes it): 'type: ${type}' is gone`;
      expect(breaking(after)).toEqual([isFixed ? gone : `${at(type, name)}: is required now`]);
    }
  });

  it("breaks where a field takes less, whichever it is", () => {
    for (const { type, name } of fields) {
      const after = changed(type, ({ properties }) => {
        properties[name] = { enum: ["only this"] };
      });
      const texts = breaking(after);
      expect(texts.length, at(type, name)).toBeGreaterThan(0);
      for (const text of texts) expect(text.startsWith(at(type, name))).toBe(true);
    }
  });

  it("breaks where it is gone itself, and may gain what nobody has to send", () => {
    const shape = structuredClone(api.shape);
    const [keyword, options] = Object.entries(shape.types.ScreenElement ?? {}).find(([, value]) =>
      Array.isArray(value),
    ) as [string, JsonSchema[]];
    const [first] = elementsOf(api).keys();
    Object.assign(shape.types, { ScreenElement: { [keyword]: options.slice(1) } });
    expect(breaking({ ...api, shape })).toEqual([
      `ScreenElement (fdash takes it): 'type: ${first ?? ""}' is gone`,
    ]);
    const more = changed("button", ({ properties }) => {
      properties.zz = { const: true };
    });
    expect(compareShapes(api.shape, more.shape)).toEqual([
      { kind: "addition", text: `${at("button", "zz")}: new optional field` },
    ]);
  });

  it("does not change after a release unless the version rises", () => {
    const fingerprint = { version: api.version, released: "v9.9.9", shape: api.shape };
    const stored = [{ folder: api.version.split(".").slice(0, 2).join("."), fingerprint }];
    const only = { ...api, supported: [api.version] };
    expect(problemsOf(only, stored)).toEqual([]);
    const after = changed("button", ({ properties }) => {
      delete properties.shortcut;
    });
    const [problem] = problemsOf({ ...after, supported: [api.version] }, stored);
    expect(problem).toContain(`breaking: ${at("button", "shortcut")}: the field is gone`);
    expect(problem).toContain(`raise the version from ${api.version} to ${raised(api.version, "breaking")}`);
  });
});
