// @vitest-environment happy-dom
import type { ScreenElement, ScreenElementOf, ScreenMessage } from "@fdash-app/contracts";
import {
  buildKeymap,
  OpenScreens,
  type ScreenClient,
  type ScreenOption,
  ScreenSession,
  type ScreenView,
} from "@fdash-app/web-core";
import { FakeChangedFiles, FakeEditLogic, fakeDigest } from "@fdash-app/web-core/testing";
import { act, cleanup, fireEvent, screen, waitFor } from "@testing-library/react";
import { useSyncExternalStore } from "react";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { ScreensProvider } from "../../features/screens/screens-context.ts";
import { ViewersProvider, type ViewersView } from "../../features/viewers/viewers-context.ts";
import { TextEditLogic } from "../../infrastructure/text-logic/text-edit-logic.ts";
import { CoreTextFiles } from "../../infrastructure/text-logic/text-files.ts";
import { fakeChangedTexts } from "../../test-support/fake-changed-texts.ts";
import { FakeTextLogic } from "../../test-support/fake-text-logic.ts";
import { renderWithApp } from "../../test-support/render.tsx";
import { ScreenDrawing } from "./screen-drawing.tsx";

const SCREEN = {
  id: "edit",
  pluginId: "editor",
  pluginName: "Editor",
  pluginVersion: "1",
} as ScreenOption;
const FILE = { rootId: "media", segments: ["a.txt"] };
type TextEdit = ScreenElementOf<"textEdit">;
const TEXT: TextEdit = { type: "textEdit", id: "text", label: "Text of a.txt", view: 1, path: FILE };

beforeEach(() => {
  vi.useFakeTimers({ shouldAdvanceTime: true });
});
afterEach(() => {
  cleanup();
  vi.useRealTimers();
  vi.restoreAllMocks();
});

function Drawn(props: {
  readonly client: ScreenClient;
  readonly subscribe: (draw: () => void) => () => void;
  readonly view: () => ScreenView;
}) {
  const view = useSyncExternalStore(props.subscribe, props.view);
  const isAway = props.client.session === undefined;
  return (
    <ScreenDrawing
      tabId="1"
      screen={SCREEN}
      client={props.client}
      view={view}
      isActive
      isAway={isAway}
      words={null}
      width={60}
    />
  );
}

function show(core = new FakeChangedFiles(), first: TextEdit = TEXT) {
  if (!core.disk.size) core.write(FILE, "one\n");
  vi.spyOn(TextEditLogic, "start").mockImplementation(
    async () => new FakeEditLogic() as unknown as TextEditLogic,
  );
  for (const name of ["read", "original", "lettersOf", "lettersIn", "isReadOnly"] as const)
    vi.spyOn(CoreTextFiles.prototype, name).mockImplementation(core.files[name]);
  FakeTextLogic.install();
  const said: ScreenMessage[] = [];
  const drawn = new Set<() => void>();
  const session = new ScreenSession(
    (message) => said.push({ ...message, n: said.length + 1 }),
    () => {
      for (const draw of drawn) draw();
    },
  );
  let isHeard = true;
  const client = {
    get session() {
      return isHeard ? session : undefined;
    },
    typing: session,
    notDrawn: vi.fn(),
  } as unknown as ScreenClient;
  let version = 0;
  const update = (element: TextEdit) => {
    version += 1;
    const button: ScreenElement = {
      type: "button",
      id: "save",
      label: "Store",
      act: { view: 1, do: "save", directly: true },
    };
    const place: ScreenElement = { type: "textPlace", id: "place", view: 1 };
    const root: ScreenElement = { type: "screen", id: "root", children: ["save", "line", element.id] };
    const line: ScreenElement = { type: "line", id: "line", children: ["place"] };
    const whole = version === 1 ? ({ whole: true } as const) : {};
    session.update({
      version,
      answers: said.length,
      ...whole,
      elements: [root, button, line, place, element],
    });
  };
  update(first);
  const kept: unknown[] = [];
  const viewers: ViewersView = {
    loaded: true,
    viewerOf: () => undefined,
    pageOf: () => undefined,
    run: () => undefined,
    commandOn: () => undefined,
    formats: { size: String, count: String, date: (ms) => `time ${ms}` },
    hasTab: () => true,
    onTabs: () => () => undefined,
    fileLeft: () => ({ byte: 0 }),
    textPlace: (_, __, path) => ({ byte: 0, view: "me", path, keep: (left) => kept.push(left) }),
  };
  const changed = fakeChangedTexts({
    subscribe: (listener) =>
      core.subscribe((payload) =>
        listener({ type: "event", message: { type: "changedFile.changed", payload } as never }),
      ),
  });
  renderWithApp(
    <ViewersProvider value={viewers}>
      <ScreensProvider
        value={{
          screenOf: () => SCREEN,
          open: new OpenScreens(() => client),
          changed,
          input: "fine",
          keymap: buildKeymap({}),
        }}
      >
        <Drawn
          client={client}
          subscribe={(draw) => {
            drawn.add(draw);
            return () => drawn.delete(draw);
          }}
          view={() => session.view}
        />
      </ScreensProvider>
    </ViewersProvider>,
    core.client,
  );
  const area = () => screen.findByRole<HTMLTextAreaElement>("textbox", { name: "Text of a.txt" });
  const type = async (letters: string) => {
    const text = await area();
    text.value += letters;
    text.setSelectionRange(text.value.length, text.value.length);
    fireEvent.input(text);
  };
  return {
    core,
    session,
    kept,
    area,
    type,
    update: (element: TextEdit) => act(() => update(element)),
    /** All that the plugin heard of the text, once it has answered what it heard before. */
    news: () => {
      act(() => {
        session.update({ version: ++version, answers: said.length, elements: [] });
      });
      return said.flatMap((one) => (one.type === "textView" ? [one] : []));
    },
    lose: () =>
      act(() => {
        isHeard = false;
      }),
  };
}

const press = (name: string) => fireEvent.click(screen.getByRole("button", { name }));
const line = () => screen.getByRole("status").textContent;

describe("a text to edit in a described screen", () => {
  it("shows the file, tells the plugin facts only and gives the core the text", async () => {
    const { core, area, type, news } = show();
    expect((await area()).value).toBe("one\n");
    await type("secret");
    await waitFor(() => expect(core.textOf(FILE)).toBe("one\nsecret"));
    await waitFor(() =>
      expect(news().at(-1)?.edit).toMatchObject({ state: "editing", isChanged: true, line: 2, column: 7 }),
    );
    expect(JSON.stringify(news())).not.toContain("secret");
    expect(screen.getByTestId("text-place").textContent).toBe("Line 2, column 7");
  });

  it("is saved by a button of the plugin, also while that is away", async () => {
    const { core, type, lose } = show();
    await type("a");
    lose();
    press("Store");
    await waitFor(() => expect([...core.kept.values()][0]?.file.saving).toBeDefined());
    act(() => core.runSaves());
    expect(core.read(FILE)).toBe("one\na");
  });

  it("disables a button while it would do nothing, whatever the plugin knows", async () => {
    const { area, type } = show();
    const store = () => screen.getByRole<HTMLButtonElement>("button", { name: "Store" });
    await area();
    expect(store().disabled).toBe(true);
    await type("a");
    expect(store().disabled).toBe(false);
    fireEvent.keyDown(await area(), { key: "z", code: "KeyZ", ctrlKey: true });
    await waitFor(() => expect(store().disabled).toBe(true));
  });

  it("does what the plugin calls, and says to which line it went", async () => {
    const { session, area, type } = show();
    await type("two\nthree");
    await act(async () => {
      expect(await session.texts.act(1, { do: "goToLine", line: 2 })).toEqual({
        result: { line: 2, lines: 3 },
      });
      await session.texts.act(1, { do: "undo" });
    });
    expect((await area()).value).toBe("one\n");
  });

  it("asks what becomes of the text when another program changed the file, and goes back into the text", async () => {
    const { core, area, type } = show();
    await type("a");
    await waitFor(() => expect(core.textOf(FILE)).toBe("one\na"));
    core.write(FILE, "other\n");
    press("Store");
    await waitFor(() => expect(line()).toBe("Another program changed the file."));
    expect(core.read(FILE)).toBe("other\n");
    press("Load the new version");
    await waitFor(async () => expect((await area()).value).toBe("other\n"));
    expect(screen.queryByRole("status")).toBeNull();
    expect((await area()).matches(":focus")).toBe(true);
  });

  it("offers what was left unsaved at another time", async () => {
    const { area } = show(await withKept());
    expect((await area()).value).toBe("one\na");
    expect((await area()).readOnly).toBe(true);
    expect(line()).toMatch(/^Here are unsaved changes from time \d+\.$/);
    press("Continue");
    await waitFor(async () => expect((await area()).readOnly).toBe(false));
  });

  it("is a text to read when the plugin wants that or it is too large, and says why", async () => {
    const { news, update, core } = show(undefined, { ...TEXT, readOnly: true });
    await waitFor(() => expect(news().at(-1)?.edit).toEqual({ state: "readOnly" }));
    for (const name of core.disk.keys()) core.disk.set(name, new Uint8Array(256 * 1024 + 1));
    update(TEXT);
    await waitFor(() => expect(news().at(-1)?.edit).toEqual({ state: "tooLarge" }));
    expect(screen.queryByRole("textbox")).toBeNull();
    const lines = screen.getAllByRole("status").map(({ textContent }) => textContent);
    expect(lines).toContain("The file is larger than 262144. It can only be read.");
  });

  it("is a text to read where nothing can be changed, and says so before anybody types", async () => {
    const core = new FakeChangedFiles();
    core.isReadOnly = true;
    const { news } = show(core);
    await waitFor(() => expect(news().at(-1)?.edit).toEqual({ state: "readOnly" }));
    expect(screen.queryByRole("textbox")).toBeNull();
    const lines = screen.getAllByRole("status").map(({ textContent }) => textContent);
    expect(lines).toContain("This file cannot be changed here.");
    expect(screen.getByRole<HTMLButtonElement>("button", { name: "Store" }).disabled).toBe(true);
  });

  it("offers what is kept of a file that cannot be changed to be read and discarded", async () => {
    const core = await withKept();
    core.isReadOnly = true;
    const { area } = show(core);
    expect((await area()).value).toBe("one\na");
    expect((await area()).readOnly).toBe(true);
    expect(line()).toMatch(
      /^This file cannot be changed here\. The unsaved changes from time \d+ are kept\.$/,
    );
    expect(screen.queryByRole("button", { name: "Continue" })).toBeNull();
    press("Discard");
    await waitFor(() => expect(core.kept.size).toBe(0));
    await waitFor(() => expect(screen.queryByRole("textbox")).toBeNull());
    expect(core.read(FILE)).toBe("one\n");
  });

  it("keeps what is not saved in sight when the plugin wants it read-only", async () => {
    const { core, area, type, update } = show();
    await type("a");
    update({ ...TEXT, readOnly: true });
    expect((await area()).value).toBe("one\na");
    press("Store");
    await waitFor(() => expect([...core.kept.values()][0]?.file.saving).toBeDefined());
    act(() => core.runSaves());
    await waitFor(() => expect(screen.queryByRole("textbox")).toBeNull());
  });

  it("is read in another encoding when the plugin says so and nothing is unsaved", async () => {
    const { area, kept, update, news } = show();
    await area();
    update({ ...TEXT, encoding: "windows-1250" });
    await waitFor(() => expect(news().at(-1)?.edit).toMatchObject({ encoding: "windows-1250" }));
    expect(kept).toContainEqual({ encoding: "windows-1250" });
  });

  it("says how the text is left with the keyboard", async () => {
    show();
    const description = "Tab writes a tab. Shift+Tab leaves the text.";
    expect(await screen.findByRole("textbox", { description })).toBeDefined();
  });
});

const digestOf = (core: FakeChangedFiles) => {
  const [bytes = new Uint8Array()] = core.disk.values();
  return fakeDigest(bytes);
};

/** "a" was typed after "one" at another time, and never saved. */
async function withKept(): Promise<FakeChangedFiles> {
  const core = new FakeChangedFiles();
  core.write(FILE, "one\n");
  await core.client.keepChangedFile({
    body: {
      path: FILE,
      plugin: "editor",
      view: "another",
      original: digestOf(core),
      encoding: "utf-8",
      steps: [{ number: 1, at: 4, went: 0, came: "61", kind: "typed", group: 1 }],
    },
  });
  return core;
}
