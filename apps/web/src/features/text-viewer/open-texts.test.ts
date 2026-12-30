// @vitest-environment happy-dom

import { cleanup, render } from "@testing-library/react";
import { createElement } from "react";
import { afterEach, beforeEach, expect, it, vi } from "vitest";
import { OwnTextSource } from "../../infrastructure/text-logic/own-text-source.ts";
import { TextLogic } from "../../infrastructure/text-logic/text-logic.ts";
import type { TextAnswers } from "../../infrastructure/text-logic/text-source.ts";
import { FakeTextLogic } from "../../test-support/fake-text-logic.ts";
import { closeText, type OpenText, openText } from "./open-texts.ts";

const OWNER = { onPlace: () => undefined, onBroken: () => undefined };
const FILE = {
  path: { rootId: "work", segments: ["a.txt"] },
  source: (answers: TextAnswers) => new OwnTextSource({ text: "", ...answers }),
  byte: 0,
  options: { wordWrap: true, lineNumbers: false },
  encoding: null,
};

let logics: FakeTextLogic[];
let closed: Set<string>;
let listeners: Set<() => void>;
const taken: (() => void)[] = [];

beforeEach(() => {
  logics = FakeTextLogic.install();
  closed = new Set();
  listeners = new Set();
});

afterEach(() => {
  for (const release of taken.splice(0)) release();
  cleanup();
  // Every tab goes, so that nothing is kept for the next test.
  closed = new Set(["left", "a", "b", "c", "d", "e"]);
  for (const listener of listeners) listener();
});

const tabs = {
  hasTab: (tabId: string) => !closed.has(tabId),
  onTabs: (listener: () => void) => {
    listeners.add(listener);
    return () => void listeners.delete(listener);
  },
};

async function open(tabId: string, isAwaited = () => true, key = tabId): Promise<OpenText> {
  const text = await openText({ tabId }, key, FILE, tabs, isAwaited);
  if (text === undefined) throw new Error("No text was opened");
  return text;
}

/** Draws it, as its tab does while it is shown. */
function show({ drawing }: OpenText): () => void {
  const { container: scroller, unmount } = render(createElement("p"));
  const release = drawing.attach(scroller, OWNER);
  const leave = () => {
    release();
    unmount();
  };
  taken.push(leave);
  return leave;
}

it("keeps the last four texts of other tabs", async () => {
  const [a, b] = [await open("a"), await open("b")];
  for (const tab of ["c", "d", "e"]) await open(tab);
  expect([a.session.isEnded, b.session.isEnded]).toEqual([true, false]);
  expect(await open("b")).toBe(b);
});

it("is one text for two that ask for it at the same time", async () => {
  const [first, second] = await Promise.all([open("a"), open("a")]);
  expect(second).toBe(first);
  expect(first.session.isEnded).toBe(false);
});

it("never ends a text that is shown, however many others are opened", async () => {
  const left = await open("left");
  show(left);
  for (const tab of ["a", "b", "c", "d", "e"]) show(await open(tab))();
  expect(left.session.isEnded).toBe(false);
  expect(left.session.key("End")).not.toBe("notMine");
});

/** Holds the start of the next logic until it is called. */
function holdStart(): () => void {
  let go: () => void = () => undefined;
  const held = new Promise<void>((resolve) => {
    go = resolve;
  });
  vi.mocked(TextLogic.start).mockImplementationOnce(async () => {
    await held;
    const logic = new FakeTextLogic();
    logics.push(logic);
    return logic as unknown as TextLogic;
  });
  return go;
}

it("opens nothing for a tab that was closed meanwhile", async () => {
  const go = holdStart();
  let isAwaited = true;
  const opening = openText({ tabId: "a" }, "a", FILE, tabs, () => isAwaited);
  isAwaited = false;
  go();
  expect(await opening).toBeUndefined();
  // Nothing was asked of the core for it.
  expect(logics[0]?.told).toEqual([]);
  // It would be taken up again if it were kept.
  await open("a");
  expect(logics).toHaveLength(2);
});

it("leaves the newer text of a tab alone when an older one comes after it", async () => {
  const go = holdStart();
  let isAwaited = true;
  const older = openText({ tabId: "a" }, "first file", FILE, tabs, () => isAwaited);
  isAwaited = false;
  const newer = await open("a", undefined, "second file");
  go();
  await older;
  expect(newer.session.isEnded).toBe(false);
});

it("ends in the place where its file is edited, so that the reader opens it anew afterwards", async () => {
  const read = await open("a");
  closeText({ tabId: "a" });
  expect(read.session.isEnded).toBe(true);
  expect(await open("a")).not.toBe(read);
});
