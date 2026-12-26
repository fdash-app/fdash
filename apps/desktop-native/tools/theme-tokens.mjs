/**
 * The colours and sizes of `packages/ui-kit/src/theme.css` as plain values for a toolkit without CSS: every `--fd-*`
 * colour in light and dark as `#rrggbbaa`, and every size of the desktop's density in pixels.
 */

const ROOT_FONT_PX = 14; // `html { font-size: var(--fd-font-size) }`

/** The declarations of the blocks before the first one for touch input: later ones do not count on a desktop. */
function declarations(css) {
  const plain = css.replace(/\/\*[\s\S]*?\*\//g, "");
  const desktop = plain.slice(
    plain.indexOf("@layer base"),
    plain.indexOf('[data-input="coarse"]', plain.indexOf("@layer base")),
  );
  const found = new Map();
  for (const [, name, value] of desktop.matchAll(/--fd-([\w-]+)\s*:\s*([^;]+);/g)) {
    found.set(name, value.replace(/\s+/g, " ").trim());
  }
  return found;
}

/** Splits `a, b(c, d), e` at its outer commas. */
function args(text) {
  const parts = [];
  let depth = 0;
  let start = 0;
  for (let index = 0; index < text.length; index += 1) {
    if (text[index] === "(") depth += 1;
    else if (text[index] === ")") depth -= 1;
    else if (text[index] === "," && depth === 0) {
      parts.push(text.slice(start, index).trim());
      start = index + 1;
    }
  }
  return [...parts, text.slice(start).trim()];
}

const call = (text, name) =>
  text.startsWith(`${name}(`) && text.endsWith(")") ? args(text.slice(name.length + 1, -1)) : null;

const toLinear = (value) => (value <= 0.04045 ? value / 12.92 : ((value + 0.055) / 1.055) ** 2.4);
const toGamma = (value) => (value <= 0.0031308 ? value * 12.92 : 1.055 * value ** (1 / 2.4) - 0.055);

function toOklab([red, green, blue]) {
  const [r, g, b] = [red, green, blue].map(toLinear);
  const l = Math.cbrt(0.4122214708 * r + 0.5363325363 * g + 0.0514459929 * b);
  const m = Math.cbrt(0.2119034982 * r + 0.6806995451 * g + 0.1073969566 * b);
  const s = Math.cbrt(0.0883024619 * r + 0.2817188376 * g + 0.6299787005 * b);
  return [
    0.2104542553 * l + 0.793617785 * m - 0.0040720468 * s,
    1.9779984951 * l - 2.428592205 * m + 0.4505937099 * s,
    0.0259040371 * l + 0.7827717662 * m - 0.808675766 * s,
  ];
}

function fromOklab([L, A, B]) {
  const l = (L + 0.3963377774 * A + 0.2158037573 * B) ** 3;
  const m = (L - 0.1055613458 * A - 0.0638541728 * B) ** 3;
  const s = (L - 0.0894841775 * A - 1.291485548 * B) ** 3;
  return [
    4.0767416621 * l - 3.3077115913 * m + 0.2309699292 * s,
    -1.2684380046 * l + 2.6097574011 * m - 0.3413193965 * s,
    -0.0041960863 * l - 0.7034186147 * m + 1.707614701 * s,
  ].map((value) => Math.min(1, Math.max(0, toGamma(Math.min(1, Math.max(0, value))))));
}

/**
 * `color-mix` of an opaque colour with `share` of itself. The only partners in the theme are white, black (no chroma, so
 * their missing hue is the other colour's, as CSS says) and `transparent`, which only thins the colour.
 */
function mix(space, first, share, second) {
  if (second[3] === 0) return [...first.slice(0, 3), first[3] * share];
  const blend = (a, b) => a.map((value, index) => value * share + b[index] * (1 - share));
  if (space === "in srgb") return [...blend(first.slice(0, 3), second.slice(0, 3)), 1];
  const [a, b] = [toOklab(first), toOklab(second)];
  const chroma = Math.hypot(a[1], a[2]);
  const mixed = chroma * share + Math.hypot(b[1], b[2]) * (1 - share);
  if (chroma < 1e-6 || Math.hypot(b[1], b[2]) > 1e-3) throw new Error("only a colour with white or black");
  return [
    ...fromOklab([a[0] * share + b[0] * (1 - share), (a[1] / chroma) * mixed, (a[2] / chroma) * mixed]),
    1,
  ];
}

/** The colour a value stands for in a scheme, or `null` when it is none. */
function colour(text, scheme, tokens) {
  if (text === "transparent") return [0, 0, 0, 0];
  const hex = /^#([0-9a-f]{6})$/i.exec(text);
  if (hex !== null)
    return [0, 2, 4].map((at) => Number.parseInt(hex[1].slice(at, at + 2), 16) / 255).concat(1);
  const variable = call(text, "var");
  if (variable !== null) {
    const value = tokens.get(variable[0].replace("--fd-", ""));
    return value === undefined ? null : colour(value, scheme, tokens);
  }
  const schemes = call(text, "light-dark");
  if (schemes !== null) return colour(schemes[scheme === "light" ? 0 : 1], scheme, tokens);
  const mixed = call(text, "color-mix");
  if (mixed === null) return null;
  const [, source, percent] = /^(.*) ([\d.]+)%$/.exec(mixed[1]);
  return mix(
    mixed[0],
    colour(source, scheme, tokens),
    Number(percent) / 100,
    colour(mixed[2], scheme, tokens),
  );
}

const hexOf = (value) =>
  `#${value
    .map((part) =>
      Math.round(part * 255)
        .toString(16)
        .padStart(2, "0"),
    )
    .join("")}`;

function pixels(value) {
  const size = /^(-?[\d.]+)(px|rem|em)$/.exec(value);
  return size === null ? null : Number((Number(size[1]) * (size[2] === "px" ? 1 : ROOT_FONT_PX)).toFixed(3));
}

export function themeTokens(css) {
  const tokens = declarations(css);
  const names = [...tokens.keys()].filter((name) => !name.startsWith("palette-"));
  const scheme = (name) =>
    Object.fromEntries(
      names.flatMap((token) => {
        const value = colour(tokens.get(token), name, tokens);
        return value === null ? [] : [[token, hexOf(value)]];
      }),
    );
  const sizes = names.flatMap((token) => {
    const value = pixels(tokens.get(token));
    return value === null ? [] : [[token, value]];
  });
  return { light: scheme("light"), dark: scheme("dark"), sizes: Object.fromEntries(sizes) };
}
