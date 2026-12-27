import type { FormSchema, pluginRuntime } from "@fdash-app/contracts";
import { pluginError } from "../plugin-error.ts";

type JsonValue = pluginRuntime.JsonValue;
type Values = Readonly<Record<string, JsonValue>>;
type Field = FormSchema["properties"][string];

/**
 * The settings of a plugin under test. With a manifest they behave as in fdash: a field that was never saved has its
 * default, and a name or a value that `contributes.settings` does not allow is an error. Without one they are what the test says.
 */
export class TestSettings {
  readonly #schema: FormSchema | undefined;
  #chosen: Values = {};
  readonly #listeners = new Set<() => Promise<void>>();
  /** Another number after each change. */
  version = 0;

  /** `isDeclared`: there is a manifest, and `schema` is all it declares. */
  constructor(isDeclared: boolean, schema: FormSchema | undefined, chosen: JsonValue = {}) {
    this.#schema = isDeclared ? (schema ?? { type: "object", properties: {} }) : undefined;
    this.choose(chosen);
  }

  /** What the plugin reads. */
  get(): Values {
    const defaults = Object.entries(this.#schema?.properties ?? {}).flatMap(([name, field]) =>
      field.default === undefined ? [] : [[name, field.default] as const],
    );
    return structuredClone({ ...Object.fromEntries(defaults), ...this.#chosen });
  }

  /** What the user chose, all of it. */
  choose(values: JsonValue): void {
    this.#chosen = this.#checked(values);
    this.version += 1;
  }

  /** `listener` looks at `version` whenever `tell` is called, until the returned function is. */
  listen(listener: () => Promise<void>): () => void {
    this.#listeners.add(listener);
    return () => void this.#listeners.delete(listener);
  }

  /** Lets every listener hear of the changes so far and of those that a listener makes. */
  async tell(): Promise<void> {
    let told: number;
    do {
      told = this.version;
      for (const listener of [...this.#listeners]) await listener();
    } while (told !== this.version);
  }

  /** What a screen saves: only the fields it changes. */
  save(values: JsonValue): Values {
    const named = this.#checked(values);
    const secret = Object.keys(named).find((name) => isSecret(this.#schema?.properties[name]));
    if (secret !== undefined) throw invalid(secret, "A plugin cannot change a secret");
    const now = this.get();
    const changed = Object.entries(named).filter(
      ([name, value]) => JSON.stringify(now[name]) !== JSON.stringify(value),
    );
    if (changed.length > 0) {
      this.#chosen = { ...this.#chosen, ...Object.fromEntries(changed) };
      this.version += 1;
    }
    return this.get();
  }

  #checked(values: JsonValue): Values {
    if (typeof values !== "object" || values === null || Array.isArray(values))
      throw pluginError("invalidInput", "Form values must be an object");
    for (const [name, value] of Object.entries(values)) {
      if (this.#schema === undefined) break;
      const field = Object.hasOwn(this.#schema.properties, name) ? this.#schema.properties[name] : undefined;
      const problem = field === undefined ? "Unknown field" : problemOf(field, value);
      if (problem !== undefined) throw invalid(name, problem);
    }
    return structuredClone(values);
  }
}

const invalid = (name: string, problem: string) => pluginError("invalidInput", `'${name}': ${problem}`);

const isSecret = (field: Field | undefined): boolean => field?.type === "string" && field.secret === true;

const characters = (count: number) => (count === 1 ? "1 character" : `${count} characters`);

/** Why fdash refuses the value of a field. */
function problemOf(field: Field, value: JsonValue): string | undefined {
  switch (field.type) {
    case "boolean":
      return typeof value === "boolean" ? undefined : "Yes or no is expected";
    case "string":
      if (typeof value !== "string") return "A text is expected";
      if (field.enum !== undefined && !field.enum.includes(value)) return "Not one of the choices";
      if (value.length < (field.minLength ?? 0)) return `At least ${characters(field.minLength ?? 0)}`;
      return value.length > (field.maxLength ?? Infinity)
        ? `At most ${characters(field.maxLength ?? 0)}`
        : undefined;
    case "array": {
      const { enum: choices } = field.items;
      if (!Array.isArray(value)) return "A list of texts is expected";
      const texts = value.filter((item) => typeof item === "string");
      if (texts.length < value.length) return "A list of texts is expected";
      const other = texts.find((text) => choices !== undefined && !choices.includes(text));
      return other === undefined ? undefined : `Not a choice: ${other}`;
    }
    case "number":
    case "integer":
      if (typeof value !== "number") return "A number is expected";
      if (field.type === "integer" && !Number.isInteger(value)) return "A whole number is expected";
      if (value < (field.minimum ?? -Infinity)) return `At least ${field.minimum}`;
      return value > (field.maximum ?? Infinity) ? `At most ${field.maximum}` : undefined;
  }
}
