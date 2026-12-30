import { readFileSync } from "node:fs";
import { join } from "node:path";
import { fileURLToPath } from "node:url";
import ts from "typescript";
import { describe, expect, it } from "vitest";
import { lengthPx } from "./css-length.ts";

/**
 * One source of truth for sizes: the sizes in `packages/ui-kit/src/density.ts` (which the
 * virtualised list and the end-to-end checks need as numbers) are the `--fd-*` tokens of `theme.css` (which the classes
 * use). Both files are read as text here because ui-kit has no Node APIs.
 */

const repo = join(fileURLToPath(new URL(".", import.meta.url)), "../../..");
const read = (file: string) => readFileSync(join(repo, "packages/ui-kit/src", file), "utf8");
const theme = read("theme.css").replace(/\/\*[\s\S]*?\*\//g, "");

type Numbers = { readonly [key: string]: number | Numbers };

/** The value of an object literal of numbers (nested), as data. */
function literal(node: ts.Expression): Numbers | number {
  if (ts.isNumericLiteral(node)) return Number(node.text);
  if (!ts.isObjectLiteralExpression(node)) throw new Error(`not a literal: ${node.getText()}`);
  return Object.fromEntries(
    node.properties.map((property) => {
      if (!ts.isPropertyAssignment(property)) throw new Error(`not a property: ${property.getText()}`);
      return [property.name.getText(), literal(property.initializer)];
    }),
  );
}

/** The exported constants of density.ts. */
function densityConstants(): Readonly<Record<string, Numbers | number>> {
  const file = ts.createSourceFile("density.ts", read("density.ts"), ts.ScriptTarget.Latest, true);
  const constants: Record<string, Numbers | number> = {};
  for (const statement of file.statements) {
    if (!ts.isVariableStatement(statement)) continue;
    for (const declaration of statement.declarationList.declarations) {
      if (declaration.initializer !== undefined) {
        constants[declaration.name.getText(file)] = literal(declaration.initializer);
      }
    }
  }
  return constants;
}

/** The `--fd-*` pixel values a rule of theme.css sets, by the rule's selector. */
function tokens(selector: string): Readonly<Record<string, number>> {
  const start = theme.indexOf(`${selector} {`);
  if (start < 0) throw new Error(`theme.css has no rule ${selector}`);
  const body = theme.slice(start, theme.indexOf("}", start));
  return Object.fromEntries(
    [...body.matchAll(/(--fd-[\w-]+):\s*(\d+)px;/g)].map(([, name = "", value = ""]) => [
      name,
      Number(value),
    ]),
  );
}

/** The tokens a rule declares, as written. */
function declared(selector: string): Readonly<Record<string, string>> {
  const start = theme.indexOf(`${selector} {`);
  if (start < 0) throw new Error(`theme.css has no rule ${selector}`);
  const body = theme.slice(start, theme.indexOf("}", start));
  return Object.fromEntries(
    [...body.matchAll(/(--fd-[\w-]+):\s*([^;]+);/g)].map(([, name = "", value = ""]) => [name, value]),
  );
}

function metricsOf(values: Readonly<Record<string, number>>) {
  return {
    rowHeight: values["--fd-row-height"],
    twoLineRowHeight: values["--fd-row2-height"],
    rowIconSize: values["--fd-row-icon-size"],
  };
}

describe("density tokens", () => {
  const constants = densityConstants();
  /** The frame's sizes for an input, with the text of the page that large. */
  const frame = (input: Readonly<Record<string, number>>, textPx = 14) => {
    const given = Object.entries({ ...fine, ...input, "--fd-font-size": textPx });
    const all = {
      ...Object.fromEntries(given.map(([name, value]) => [name, `${value}px`])),
      ...declared(':root,\n  [data-input="coarse"]'),
    };
    const px = (name: string) => lengthPx(`var(${name})`, all);
    return {
      unit: px("--fd-unit"),
      bar: px("--fd-bar-height"),
      control: px("--fd-control-height"),
      inLine: px("--fd-line-control-height"),
    };
  };
  const fine = tokens(":root");
  const compact = tokens('[data-input="coarse"]');
  const comfortable = { ...compact, ...tokens('[data-input="coarse"][data-density="comfortable"]') };

  it("are the numbers of density.ts for fine input and both coarse densities", () => {
    const smallest = { ...fine, ...tokens('[data-input="fine"][data-item-size="smallest"]') };
    const itemsOf = (values: Readonly<Record<string, number>>) => ({
      ...metricsOf(values),
      rowHeight: values["--fd-item-row-height"],
    });
    expect({ small: itemsOf(fine), smallest: itemsOf(smallest) }).toEqual(constants.FINE_METRICS);
    // The rows of everything else stay: they are those of the small items.
    expect(metricsOf(fine).rowHeight).toBe(fine["--fd-item-row-height"]);
    expect({ compact: metricsOf(compact), comfortable: metricsOf(comfortable) }).toEqual(
      constants.COARSE_METRICS,
    );
  });

  it("give the action bar's slot as the touch hit area: a control and the gap after it", () => {
    expect(constants.ACTION_BAR_SLOT_PX).toBe(compact["--fd-hit-area"]);
    expect(constants.ACTION_BAR_SLOT_PX).toBe(frame(compact).control + (compact["--fd-control-gap"] ?? 0));
    expect(comfortable["--fd-hit-area"]).toBe(constants.ACTION_BAR_SLOT_PX);
  });

  it("keep the touch hit area at 44 px, the row icon's target at 48 px or more, controls at 36 px or less", () => {
    expect(compact["--fd-hit-area"]).toBe(44);
    expect(compact["--fd-row-icon-hit"]).toBeGreaterThanOrEqual(48);
    expect(frame(compact).control).toBeLessThanOrEqual(36);
    expect(frame(comfortable).control).toBeLessThanOrEqual(36);
  });

  it("are all known to the class merge of cn() (THEME_SPACING, THEME_TEXT in cn.ts)", () => {
    const listed = (name: string) =>
      [
        ...(read("cn.ts").match(new RegExp(`${name} = \\[([^\\]]*)\\]`))?.[1] ?? "").matchAll(/"([\w-]+)"/g),
      ].map((match) => match[1]);
    const declared = (prefix: string) =>
      [...theme.matchAll(new RegExp(`--${prefix}-([\\w-]+):`, "g"))].map((match) => match[1]);
    expect(new Set(listed("THEME_SPACING"))).toEqual(new Set(declared("spacing")));
    expect(new Set(listed("THEME_TEXT"))).toEqual(new Set(declared("text")));
  });

  it("make the unit of density.ts at the usual size of text, which is that of the theme", () => {
    expect(fine["--fd-font-size"]).toBe(14);
    expect({
      fine: frame(fine).unit,
      compact: frame(compact).unit,
      comfortable: frame(comfortable).unit,
    }).toEqual(constants.UNIT_PX);
  });

  it("make a bar one and a half units, in whole pixels", () => {
    expect(frame(fine)).toEqual({ unit: 22, bar: 33, control: 24, inLine: 21 });
    expect(frame(compact)).toEqual({ unit: 30, bar: 45, control: 36, inLine: 29 });
    expect(frame(comfortable)).toEqual({ unit: 34, bar: 51, control: 36, inLine: 33 });
  });

  it("let the unit grow with the text: always a line of it, always even, never less than the input needs", () => {
    expect([14, 17.5, 21, 28].map((text) => frame(fine, text).unit)).toEqual([22, 28, 34, 44]);
    expect([14, 17.5, 21, 28].map((text) => frame(compact, text).unit)).toEqual([30, 30, 34, 44]);
    for (const input of [fine, compact, comfortable]) {
      for (let text = 8; text <= 40; text += 0.5) {
        const { unit, bar, control, inLine } = frame(input, text);
        expect(unit % 2, `${unit} px at ${text} px`).toBe(0);
        expect(inLine).toBeGreaterThanOrEqual(1.5 * text);
        // A bar keeps room around its buttons, besides its dividing line.
        expect(bar - 1 - control).toBeGreaterThan(0);
      }
    }
  });

  it("give a dual-layout panel the same smallest width in both", () => {
    expect(fine["--fd-panel-min-width"]).toBe(constants.PANEL_MIN_WIDTH_PX);
  });

  it("fail when a constant and its token differ", () => {
    const { small } = constants.FINE_METRICS as Numbers;
    expect(metricsOf({ ...fine, "--fd-row-height": 30 })).not.toEqual(small);
  });
});
