/** The messages of a page in the cases, and how a large or deep value is written there. */

export const TOKEN = "page-token-0123456789abcdef";

export const READY = ["receive", { type: "ready", protocolVersion: 2 }];

export const call = (id, method, params, token = TOKEN) => [
  "receive",
  { type: "rpc.call", token, id, method, params },
];

export const key = (code, held = {}, token = TOKEN) => [
  "receive",
  { type: "key", token, code, ctrl: false, alt: false, shift: false, meta: false, ...held },
];

export const leave = (token = TOKEN) => ["receive", { type: "focus.leave", token }];

/** `{ $text: n }` stands for a text of `n` letters, `{ $nested: n }` for `n` lists in each other. */
export function written(value) {
  if (Array.isArray(value)) return value.map(written);
  if (typeof value !== "object" || value === null) return value;
  if ("$text" in value) return "x".repeat(value.$text);
  if ("$nested" in value) {
    let nested = 1;
    for (let level = 0; level < value.$nested; level += 1) nested = [nested];
    return nested;
  }
  return Object.fromEntries(Object.entries(value).map(([name, each]) => [name, written(each)]));
}
