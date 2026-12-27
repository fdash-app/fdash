import { describe, expect, it } from "vitest";
import { expressionOf, matchesIn } from "./find-text.ts";

function found(text: string, query: string, matchCase = false): string[] {
  const expression = expressionOf({ query, matchCase });
  if (expression === undefined) return [];
  return matchesIn(text, expression).map(({ at, length }) => text.slice(at, at + length));
}

describe("what a query finds in the text of a page", () => {
  it("ignores case unless asked not to, and never an accent", () => {
    expect(found("Lantern lantern LANTERN", "lantern")).toEqual(["Lantern", "lantern", "LANTERN"]);
    expect(found("Lantern lantern LANTERN", "lantern", true)).toEqual(["lantern"]);
    expect(found("\u017dlu\u0165 zlut", "\u017elu\u0165")).toEqual(["\u017dlu\u0165"]);
    expect(found("zlut", "\u017elut")).toEqual([]);
    // Typed as a letter and its accent.
    expect(found("caf\u00e9", "cafe\u0301")).toEqual(["caf\u00e9"]);
    // As in the text viewer: one letter stays one, whatever the language.
    expect(found("\u0130 \u0131 \u1e9e", "i")).toEqual([]);
    expect(found("stra\u1e9ee", "stra\u00dfe")).toEqual(["stra\u1e9ee"]);
  });

  it("takes the end of a line for a space", () => {
    expect(found("the copper\nlantern", "copper lantern")).toEqual(["copper\nlantern"]);
    expect(found("copper  \n lantern", "copper lantern")).toEqual(["copper  \n lantern"]);
    expect(found("copper lantern", "copperlantern")).toEqual([]);
  });

  it("takes the end of the page for a space at the end of the query, and its beginning for one before it", () => {
    expect(found("the lantern", "lantern ")).toEqual(["lantern"]);
    expect(found("lantern x lanterns", "lantern ")).toEqual(["lantern "]);
    expect(found("lantern x", " lantern")).toEqual(["lantern"]);
    expect(found("a lantern", " lantern")).toEqual([" lantern"]);
  });

  it("finds a word that is broken without a hyphen: a soft one that pdf.js left out, or Chinese", () => {
    expect(found("har\nbour", "harbour")).toEqual(["har\nbour"]);
    expect(found("\u65e5\n\u672c\u8a9e", "\u65e5\u672c\u8a9e")).toEqual(["\u65e5\n\u672c\u8a9e"]);
    // Two words cannot be told from it.
    expect(found("foo\nbar", "foobar")).toEqual(["foo\nbar"]);
    expect(found("har\n\nbour 1\n2", "harbour")).toEqual([]);
    expect(found("1\n2", "12")).toEqual([]);
  });

  it("finds a word that a hyphen breaks at the end of a line, and one with a hyphen of its own", () => {
    expect(found("a lan-\ntern", "lantern")).toEqual(["lan-\ntern"]);
    expect(found("a lan\u00ad\ntern", "lantern")).toEqual(["lan\u00ad\ntern"]);
    expect(found("well-\nknown", "well-known")).toEqual(["well-\nknown"]);
    expect(found("well\u2010known", "well-known")).toEqual(["well\u2010known"]);
    expect(found("well-known", "wellknown")).toEqual([]);
  });

  it("finds printed quotation marks by those of the keyboard", () => {
    expect(found("it\u2019s \u201cso\u201d", `it's "so"`)).toEqual(["it\u2019s \u201cso\u201d"]);
  });

  it("takes signs of expressions as they are", () => {
    expect(found("1.5 (a+b)* 125 [x]|y\\z", "1.5")).toEqual(["1.5"]);
    expect(found("1.5 (a+b)* 125 [x]|y\\z", "(a+b)*")).toEqual(["(a+b)*"]);
    expect(found("1.5 (a+b)* 125 [x]|y\\z", "[x]|y\\z")).toEqual(["[x]|y\\z"]);
    expect(found("a/b{2}^$?", "a/b{2}^$?")).toEqual(["a/b{2}^$?"]);
  });

  it("searches nothing for nothing", () => {
    expect(expressionOf({ query: "", matchCase: false })).toBeUndefined();
    expect(expressionOf({ query: "  ", matchCase: false })).toBeUndefined();
  });
});
