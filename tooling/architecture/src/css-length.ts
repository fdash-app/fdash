/**
 * What a length of theme.css comes to in pixels, for the density checks: `calc()`, `max()` and `round(up, value, step)`
 * of pixels, numbers and other tokens.
 */

/** The part of a formula, or a sign between two parts. */
const PART = /\s*(--[\w-]+|[a-z]+\(|[\d.]+(?:px)?|[-+*/(),]|[a-z]+)/y;

function partsOf(text: string): string[] {
  const parts: string[] = [];
  PART.lastIndex = 0;
  while (PART.lastIndex < text.trimEnd().length) {
    const found = PART.exec(text)?.[1];
    if (found === undefined) throw new Error(`not a length: ${text}`);
    parts.push(found);
  }
  return parts;
}

/** The value of `text`, with the other tokens' values from `tokens` (their text as declared). */
export function lengthPx(text: string, tokens: Readonly<Record<string, string>>): number {
  const parts = partsOf(text);
  let at = 0;
  const take = (wanted?: string): string => {
    const part = parts[at];
    if (part === undefined || (wanted !== undefined && part !== wanted)) {
      throw new Error(`not a length: ${text}`);
    }
    at += 1;
    return part;
  };
  const list = (): number[] => {
    const values = [sum()];
    while (parts[at] === ",") {
      take();
      values.push(sum());
    }
    take(")");
    return values;
  };
  const value = (): number => {
    const part = take();
    if (part === "var(") {
      const name = take();
      take(")");
      const declared = tokens[name];
      if (declared === undefined) throw new Error(`no token ${name}`);
      return lengthPx(declared, tokens);
    }
    if (part === "(" || part === "calc(") return list()[0] ?? 0;
    if (part === "max(") return Math.max(...list());
    if (part === "round(") {
      take("up");
      take(",");
      const [length = 0, step = 1] = list();
      return Math.ceil(length / step) * step;
    }
    if (!/^[\d.]+(px)?$/.test(part)) throw new Error(`not a length: ${text}`);
    return Number.parseFloat(part);
  };
  const product = (): number => {
    let result = value();
    while (parts[at] === "*" || parts[at] === "/") {
      result = take() === "*" ? result * value() : result / value();
    }
    return result;
  };
  function sum(): number {
    let result = product();
    while (parts[at] === "+" || parts[at] === "-") {
      result = take() === "+" ? result + product() : result - product();
    }
    return result;
  }
  const result = sum();
  if (at < parts.length) throw new Error(`not a length: ${text}`);
  return result;
}
