// @vitest-environment happy-dom
import type {
  PluginDto,
  PluginSettingsResponseDto,
  RestartStateDto,
  StagedPluginDto,
} from "@fdash-app/contracts";
import type { CoreClient, CoreClientError, UploadFile } from "@fdash-app/web-core";
import { act, cleanup, fireEvent, screen, waitFor, within } from "@testing-library/react";
import { afterEach, describe, expect, it, vi } from "vitest";
import { showSettings } from "../../test-support/settings-window.tsx";

afterEach(cleanup);

const enabled: PluginDto = {
  id: "checksum",
  name: "Checksums",
  version: "1.0.0",
  source: "builtin",
  status: "enabled",
  permissions: { fs: "read", network: [] },
  commands: [],
};
const crashed: PluginDto = {
  ...enabled,
  id: "movies",
  name: "Movies",
  source: "installed",
  status: "autoDisabled",
  reason: "Crashed 3 times in 10 minutes",
  permissions: { fs: "none", network: ["api.example.org"] },
};
const idle: RestartStateDto = { status: "idle", pendingChanges: false, runningJobs: 0, startId: "s1" };
const staged: StagedPluginDto = {
  token: "staged-token-0001",
  plugin: {
    id: "posters",
    name: "Posters",
    version: "2.0.0",
    permissions: { fs: "read", network: ["img.example.org"] },
  },
  expiresAt: 0,
};

/** The plugin of the package, as the list has it. */
const posters: PluginDto = {
  ...enabled,
  id: "posters",
  name: "Posters",
  version: "2.0.0",
  source: "installed",
};

/** The same once its package was confirmed. */
const waits: PluginDto = { ...posters, pending: { kind: "install", version: "2.0.0" } };
/** Neither installed nor failed. */
const UNSURE = "Posters 2.0.0 waits for the restart.";

const LOST: CoreClientError = { kind: "network", message: "Failed to fetch" };
const GONE: CoreClientError = { kind: "api", code: "NOT_FOUND", message: "No staged plugin package" };
const REFUSED: CoreClientError = {
  kind: "api",
  code: "IO_ERROR",
  message: "The package could not be staged",
};

/** A core with these plugins; records the calls the page makes. */
function core(plugins: PluginDto[], restart: RestartStateDto = idle) {
  const calls: string[] = [];
  const client: Partial<CoreClient> = {
    listPlugins: async () => ({
      ok: true,
      value: { plugins: [...plugins], restartRequired: restart.pendingChanges },
    }),
    getRestartState: async () => ({ ok: true, value: restart }),
    enablePlugin: async ({ params: { id } }) => {
      calls.push(`enable ${id}`);
      return { ok: true, value: { ...crashed, status: "enabled" } };
    },
    installPlugin: async (file) => {
      calls.push(`upload ${file.name}`);
      return { ok: true, value: staged };
    },
    confirmPluginInstall: async ({ params: { token } }) => {
      calls.push(`confirm ${token}`);
      return { ok: true, value: { plugin: enabled, effective: "afterRestart" } };
    },
    removePlugin: async ({ params: { id }, query }) => {
      calls.push(`remove ${id} ${query?.deleteData === "true"}`);
      return { ok: true, value: { plugin: crashed, effective: "afterRestart" } };
    },
    requestRestart: async ({ body: { mode } }) => {
      calls.push(`restart ${mode}`);
      return { ok: true, value: { ...idle, status: "restarting", mode, requestedAt: 1 } };
    },
    cancelRestart: async () => {
      calls.push("cancel restart");
      return { ok: true, value: idle };
    },
  };
  return { calls, client };
}

function show(client: Partial<CoreClient>, files: readonly UploadFile[] = []) {
  const notices: string[] = [];
  const settings = showSettings(client, {
    pickFiles: async () => files,
    notify: (text) => notices.push(text),
  });
  settings.go("Plugins");
  return { notices, ...settings };
}

/** The entry of a plugin in the list. */
const entry = (name: string) => screen.findByRole("region", { name });
/** Opens the page of a plugin. */
const openPlugin = async (name: string) =>
  fireEvent.click(within(await entry(name)).getByRole("button", { name }));
/** What a screen reader says after the name of an element. */
const describedBy = (element: HTMLElement) =>
  (element.getAttribute("aria-describedby") ?? "")
    .split(" ")
    .map((id) => element.ownerDocument.getElementById(id)?.textContent)
    .join(", ");

describe("the plugins page (brief 8.8, 11.11)", () => {
  it("opens a plugin's page: a key is only set or not, each setting is saved on its own", async () => {
    const { calls, client } = core([{ ...crashed, hasSettings: true }]);
    const patches: unknown[] = [];
    const schema: PluginSettingsResponseDto["schema"] = {
      type: "object",
      properties: {
        apiKey: { type: "string", title: "API key", secret: true },
        folderTemplate: { type: "string", title: "Folder name", default: "{title}" },
      },
    };
    client.getPluginSettings = async () => ({
      ok: true,
      value: { revision: 4, schema, values: {}, sets: { phone: {} }, secrets: { apiKey: false } },
    });
    client.updatePluginSettings = async ({ params: { id }, body: patch, revision }) => {
      patches.push([id, patch, revision]);
      return {
        ok: true,
        value: { revision: revision + 1, schema, values: {}, sets: { phone: {} }, secrets: { apiKey: true } },
      };
    };
    show(client);
    await openPlugin("Movies");
    const row = await screen.findByRole("group", { name: "API key" });
    const key = within(row);
    expect(row.textContent).toContain("Not set");
    fireEvent.click(key.getByRole("button", { name: "Set…" }));
    const typed = key.getByLabelText("New value of API key");
    expect(typed).toHaveProperty("type", "password");
    fireEvent.change(typed, { target: { value: "k-123" } });
    fireEvent.click(key.getByRole("button", { name: "Save" }));
    await waitFor(() => expect(patches).toEqual([["movies", { values: { apiKey: "k-123" } }, 4]]));
    // The field is gone with what was typed, and the key can be replaced or removed.
    await key.findByRole("button", { name: "Remove" });
    expect(key.queryByLabelText("New value of API key")).toBeNull();

    const folder = screen.getByRole("textbox", { name: "Folder name" });
    expect(folder).toHaveProperty("value", "{title}");
    fireEvent.change(folder, { target: { value: "{title} ({year})" } });
    expect(patches).toHaveLength(1);
    fireEvent.keyDown(folder, { key: "Enter" });
    await waitFor(() =>
      expect(patches[1]).toEqual(["movies", { values: { folderTemplate: "{title} ({year})" } }, 5]),
    );
    expect(calls).toEqual([]);
  });

  it("offers a reset of what the screens of a plugin remember, only where there is something", async () => {
    const { client } = core([enabled, crashed]);
    const forgotten: string[] = [];
    let isReached = false;
    client.listRemembered = async ({ params: { id } }) => ({
      ok: true,
      value: { items: id === "movies" ? [{ screenId: "movies.list", device: "phone" }] : [] },
    });
    client.forgetRemembered = async ({ params: { id } }) => {
      if (!isReached) return { ok: false, error: LOST };
      forgotten.push(id);
      return { ok: true, value: null };
    };
    const { go } = show(client);
    await openPlugin("Checksums");
    await screen.findByRole("heading", { name: "Checksums" });
    expect(screen.queryByRole("heading", { name: "Views" })).toBeNull();
    go("Plugins");
    await openPlugin("Movies");
    await screen.findByRole("heading", { name: "Views" });
    fireEvent.click(screen.getByRole("button", { name: "Reset" }));
    await screen.findByRole("alert");
    isReached = true;
    fireEvent.click(screen.getByRole("button", { name: "Reset" }));
    const said = () => screen.getAllByRole("status").map(({ textContent }) => textContent);
    await waitFor(() => expect(said().join()).toContain("Reset."));
    expect(forgotten).toEqual(["movies"]);
  });

  /** The core with a plugin that has a text and a number, whose values it keeps; `accepts` a change or not. */
  function withValues(values: Record<string, string>, accepts: () => boolean = () => true) {
    const { client } = core([{ ...crashed, hasSettings: true }]);
    const schema: PluginSettingsResponseDto["schema"] = {
      type: "object",
      properties: {
        folder: { type: "string", title: "Folder name", default: "{title}" },
        count: { type: "integer", title: "Count", default: 5 },
      },
    };
    let now: PluginSettingsResponseDto = { revision: 1, schema, values, sets: { phone: {} }, secrets: {} };
    client.getPluginSettings = async () => ({ ok: true, value: now });
    client.updatePluginSettings = async ({ body, query }) => {
      if (!accepts()) return { ok: false, error: { kind: "network", message: "offline" } };
      const changed = (own: typeof now.values) =>
        Object.fromEntries(
          Object.entries({ ...own, ...body.values }).filter(([, value]) => value !== null),
        ) as typeof now.values;
      now = {
        ...{ ...now, revision: now.revision + 1 },
        ...(query?.set === undefined
          ? { values: changed(now.values) }
          : { sets: { phone: changed(now.sets.phone) } }),
      };
      return { ok: true, value: now };
    };
    return client;
  }
  const type = (field: HTMLElement, value: string) => {
    fireEvent.change(field, { target: { value } });
    fireEvent.blur(field);
  };
  const status = () => screen.getByTestId("settings-status").textContent;

  it("shows what holds in an emptied field once it is saved, also when that is what held before", async () => {
    show(withValues({}));
    await openPlugin("Movies");
    const folder = await screen.findByRole("textbox", { name: "Folder name" });
    type(folder, "");
    await waitFor(() => expect(status()).toBe("Saved"));
    await waitFor(() => expect(folder).toHaveProperty("value", "{title}"));
    // For the phone that is the value of Everywhere.
    type(folder, "abc");
    fireEvent.click(await screen.findByRole("radio", { name: "Phone" }));
    const onPhone = screen.getByRole("textbox", { name: "Folder name" });
    await waitFor(() => expect(onPhone).toHaveProperty("value", "abc"));
    type(onPhone, "");
    await waitFor(() => expect(onPhone).toHaveProperty("value", "abc"));
    expect(status()).toBe("Saved");
  });

  it("is searched with one request for the settings of all plugins", async () => {
    const client = withValues({});
    const read = client.getPluginSettings;
    let requests = 0;
    client.listPluginSettings = async () => {
      requests += 1;
      const answer = await read?.({ params: { id: "movies" } });
      if (answer?.ok !== true) throw new Error("No settings");
      return { ok: true, value: { items: [{ pluginId: "movies", settings: answer.value }] } };
    };
    const { search } = show(client);
    search("folder name");
    expect(await screen.findByRole("textbox", { name: "Folder name" })).toHaveProperty("value", "{title}");
    expect(requests).toBe(1);
  });

  it("keeps what was typed and is not saved, also when its page is left", async () => {
    let isReached = false;
    const { go } = show(withValues({}, () => isReached));
    await openPlugin("Movies");
    type(await screen.findByRole("textbox", { name: "Count" }), "many");
    type(screen.getByRole("textbox", { name: "Folder name" }), "abc");
    await waitFor(() => expect(screen.getAllByRole("alert")).toHaveLength(2));
    go("Appearance");
    expect(screen.getByRole("alert").textContent).toContain("Not saved: Movies: Folder name");
    fireEvent.click(screen.getByRole("button", { name: "Show" }));
    const folder = await screen.findByRole("textbox", { name: "Folder name" });
    expect(folder).toHaveProperty("value", "abc");
    expect(screen.getByRole("textbox", { name: "Count" })).toHaveProperty("value", "many");
    isReached = true;
    fireEvent.click(screen.getByRole("button", { name: "Try again" }));
    await waitFor(() => expect(folder.getAttribute("aria-invalid")).not.toBe("true"));
    expect(folder).toHaveProperty("value", "abc");
    expect(status()).toBe("Not saved");
    type(screen.getByRole("textbox", { name: "Count" }), "");
    await waitFor(() => expect(status()).toBe("Saved"));
    await waitFor(() => expect(screen.getByRole("textbox", { name: "Count" })).toHaveProperty("value", "5"));
  });

  it("lists each plugin with why it does not run and a switch; its page has the facts and the actions", async () => {
    const { calls, client } = core([enabled, crashed]);
    show(client);
    const movies = await entry("Movies");
    expect(movies.textContent).toContain("Disabled after repeated crashes: Crashed 3 times in 10 minutes");
    const on = within(movies).getByRole("switch", { name: "Movies" });
    expect(on.getAttribute("aria-checked")).toBe("false");
    fireEvent.click(on);
    await waitFor(() => expect(calls).toEqual(["enable movies"]));
    await openPlugin("Movies");
    expect(screen.getAllByRole("definition").map((fact) => fact.textContent)).toEqual([
      "1.0.0",
      "Installed from a file",
      "Connect to api.example.org from the server",
      "Disabled after repeated crashes: Crashed 3 times in 10 minutes",
    ]);
    fireEvent.click(screen.getByRole("button", { name: "Back to the plugins" }));
    await openPlugin("Checksums");
    expect(screen.queryByRole("button", { name: "Remove…" })).toBeNull();
  });

  it("marks the built-in plugins, for the eye, for a screen reader and for the search", async () => {
    const { client } = core([enabled, crashed]);
    const { search } = show(client);
    const checksums = await entry("Checksums");
    expect(checksums.textContent).toContain("Built in");
    expect(describedBy(checksums)).toBe("1.0.0, Built in");
    expect(describedBy(within(checksums).getByRole("button", { name: "Checksums" }))).toContain("Built in");
    expect((await entry("Movies")).textContent).not.toContain("Built in");
    search("built in");
    await waitFor(() => expect(screen.queryByRole("region", { name: "Movies" })).toBeNull());
    expect(await entry("Checksums")).toBeTruthy();
  });

  it("shows a package's permissions and the trust statement before it installs anything", async () => {
    const { calls, client } = core([enabled]);
    const { dialog, notices } = show(client, [{ name: "posters.fdplug", size: 10 }]);
    fireEvent.click(await within(dialog()).findByRole("button", { name: "Install from file…" }));
    const confirm = await screen.findByRole("dialog", { name: "Install Posters 2.0.0?" });
    expect(confirm.textContent).toContain("Read your files");
    expect(confirm.textContent).toContain("Connect to img.example.org from the server");
    expect(confirm.textContent).toContain("its network permissions cannot be enforced");
    expect(calls).toEqual(["upload posters.fdplug"]);
    fireEvent.click(within(confirm).getByRole("button", { name: "Install" }));
    await waitFor(() => expect(calls).toContain("confirm staged-token-0001"));
    expect(notices).toEqual(["Posters installs after a restart"]);
  });

  it("says that a package changes files without asking, and takes that back on the plugin's page", async () => {
    const permissions: PluginDto["permissions"] = { fs: "read", network: [], changes: "direct" };
    const editor: PluginDto = { ...enabled, id: "editor", name: "Editor", permissions };
    const plugins = [enabled, editor];
    const { client } = core(plugins);
    const asked: unknown[] = [];
    client.installPlugin = async () => ({
      ok: true,
      value: { ...staged, plugin: { ...staged.plugin, permissions } },
    });
    client.setPluginChanges = async ({ params: { id }, body: { changes } }) => {
      asked.push([id, changes]);
      const value = changes === "preview" ? { ...editor, previewsAll: true as const } : editor;
      plugins[1] = value;
      return { ok: true, value };
    };
    const { dialog } = show(client, [{ name: "posters.fdplug", size: 10 }]);
    fireEvent.click(await within(dialog()).findByRole("button", { name: "Install from file…" }));
    const confirm = await screen.findByRole("dialog", { name: "Install Posters 2.0.0?" });
    expect(confirm.textContent).toContain("Change your files without asking first");
    fireEvent.click(within(confirm).getByRole("button", { name: "Cancel" }));

    await openPlugin("Editor");
    const button = await screen.findByRole("switch", { name: "Change files without asking" });
    expect(button.getAttribute("aria-checked")).toBe("true");
    expect(describedBy(button)).toContain("Off, you see each change first.");
    fireEvent.click(button);
    await waitFor(() => expect(button.getAttribute("aria-checked")).toBe("false"));
    fireEvent.click(button);
    await waitFor(() => expect(button.getAttribute("aria-checked")).toBe("true"));
    expect(asked).toEqual([
      ["editor", "preview"],
      ["editor", "direct"],
    ]);
    fireEvent.click(screen.getByRole("button", { name: "Back to the plugins" }));
    await openPlugin(enabled.name);
    expect(screen.queryByRole("switch", { name: "Change files without asking" })).toBeNull();
  });

  it("keeps the question of an install that failed, says why, and tries again", async () => {
    const { calls, client } = core([enabled]);
    const answers = [
      { ok: false, error: { kind: "api", code: "VALIDATION_ERROR", message: "Malformed request" } },
      { ok: true, value: { plugin: enabled, effective: "afterRestart" } },
    ] as const;
    const confirmPluginInstall: CoreClient["confirmPluginInstall"] = async () => {
      const answer = answers[calls.filter((call) => call === "confirm").length];
      calls.push("confirm");
      if (answer === undefined) throw new Error("confirmed too often");
      return answer;
    };
    const { dialog, notices } = show({ ...client, confirmPluginInstall }, [{ name: "a.fdplug", size: 10 }]);
    fireEvent.click(await within(dialog()).findByRole("button", { name: "Install from file…" }));
    const question = await screen.findByRole("dialog", { name: "Install Posters 2.0.0?" });
    const install = within(question).getByRole("button", { name: "Install" });
    fireEvent.click(install);
    // A second press while the first is under way counts for nothing.
    fireEvent.click(install);
    const why = await within(question).findByRole("alert");
    expect(why.textContent).toBe("The plugin could not be changed: The request is not valid.");
    expect(screen.getAllByRole("alert", { hidden: true })).toHaveLength(1);
    expect([calls.filter((call) => call === "confirm").length, notices]).toEqual([1, []]);
    fireEvent.click(install);
    await waitFor(() => expect(notices).toEqual(["Posters installs after a restart"]));
    expect(screen.queryByRole("dialog", { name: "Install Posters 2.0.0?" })).toBeNull();
  });

  it("does not ask again for a package that fdash has discarded", async () => {
    const { client } = core([enabled]);
    const confirmPluginInstall: CoreClient["confirmPluginInstall"] = async () => ({
      ok: false,
      error: { kind: "api", code: "NOT_FOUND", message: "No staged plugin package with this token" },
    });
    const { dialog } = show({ ...client, confirmPluginInstall }, [{ name: "a.fdplug", size: 10 }]);
    fireEvent.click(await within(dialog()).findByRole("button", { name: "Install from file…" }));
    const question = await screen.findByRole("dialog", { name: "Install Posters 2.0.0?" });
    fireEvent.click(within(question).getByRole("button", { name: "Install" }));
    await waitFor(() => expect(screen.queryByRole("dialog", { name: "Install Posters 2.0.0?" })).toBeNull());
    expect(within(dialog()).getByRole("alert").textContent).toContain("could not be changed");
  });

  it("cannot be cancelled while it installs", async () => {
    const { client } = core([enabled]);
    const answer = Promise.withResolvers<Awaited<ReturnType<CoreClient["confirmPluginInstall"]>>>();
    const confirmPluginInstall: CoreClient["confirmPluginInstall"] = () => answer.promise;
    const { dialog, notices } = show({ ...client, confirmPluginInstall }, [{ name: "a.fdplug", size: 10 }]);
    fireEvent.click(await within(dialog()).findByRole("button", { name: "Install from file…" }));
    const question = await screen.findByRole("dialog", { name: "Install Posters 2.0.0?" });
    const cancel = within(question).getByRole("button", { name: "Cancel" });
    expect(cancel.getAttribute("aria-disabled")).toBe("false");
    fireEvent.click(within(question).getByRole("button", { name: "Install" }));
    expect(cancel.getAttribute("aria-disabled")).toBe("true");
    fireEvent.click(cancel);
    fireEvent.keyDown(question, { key: "Escape" });
    expect(screen.queryByRole("dialog", { name: "Install Posters 2.0.0?" })).not.toBeNull();
    answer.resolve({ ok: false, error: { kind: "api", code: "VALIDATION_ERROR", message: "Refused" } });
    await within(question).findByRole("alert");
    fireEvent.click(cancel);
    expect(screen.queryByRole("dialog", { name: "Install Posters 2.0.0?" })).toBeNull();
    expect(notices).toEqual([]);
  });

  it.each([
    ["the answer got lost", { kind: "network", message: "Failed to fetch" }],
    ["it was sent again", { kind: "api", code: "NOT_FOUND", message: "No staged plugin package" }],
  ] as const)("counts as done when the plugin waits for the restart although %s", async (_why, error) => {
    const plugins = [enabled];
    const { client } = core(plugins);
    const confirmPluginInstall: CoreClient["confirmPluginInstall"] = async () => {
      plugins.push({ ...posters, pending: { kind: "install", version: "2.0.0" } });
      return { ok: false, error };
    };
    const { dialog, notices } = show({ ...client, confirmPluginInstall }, [{ name: "a.fdplug", size: 10 }]);
    fireEvent.click(await within(dialog()).findByRole("button", { name: "Install from file…" }));
    const question = await screen.findByRole("dialog", { name: "Install Posters 2.0.0?" });
    fireEvent.click(within(question).getByRole("button", { name: "Install" }));
    await waitFor(() => expect(notices).toEqual(["Posters installs after a restart"]));
    expect(screen.queryByRole("dialog", { name: "Install Posters 2.0.0?" })).toBeNull();
    expect(within(dialog()).queryByRole("alert")).toBeNull();
    expect(await entry("Posters")).toBeTruthy();
  });

  it("can be left when the core does not answer for long, and tells what became of it", async () => {
    const plugins = [enabled];
    const { client } = core(plugins);
    const answer = Promise.withResolvers<Awaited<ReturnType<CoreClient["confirmPluginInstall"]>>>();
    const confirmPluginInstall: CoreClient["confirmPluginInstall"] = () => answer.promise;
    const { dialog, notices } = show({ ...client, confirmPluginInstall }, [{ name: "a.fdplug", size: 10 }]);
    fireEvent.click(await within(dialog()).findByRole("button", { name: "Install from file…" }));
    const question = await screen.findByRole("dialog", { name: "Install Posters 2.0.0?" });
    const cancel = within(question).getByRole("button", { name: "Cancel" });
    vi.useFakeTimers();
    try {
      fireEvent.click(within(question).getByRole("button", { name: "Install" }));
      act(() => void vi.advanceTimersByTime(9_999));
      expect(cancel.getAttribute("aria-disabled")).toBe("true");
      act(() => void vi.advanceTimersByTime(1));
    } finally {
      vi.useRealTimers();
    }
    expect(cancel.getAttribute("aria-disabled")).toBe("false");
    plugins.push({ ...posters, pending: { kind: "install", version: "2.0.0" } });
    fireEvent.click(cancel);
    expect(screen.queryByRole("dialog", { name: "Install Posters 2.0.0?" })).toBeNull();
    expect(await entry("Posters")).toBeTruthy();
    expect(notices).toEqual([]);
    answer.resolve({ ok: false, error: { kind: "network", message: "Failed to fetch" } });
    await waitFor(() => expect(notices).toEqual(["Posters installs after a restart"]));
  });

  it("says only what is known when another package of the same version was installed just before", async () => {
    const plugins = [enabled];
    const { client } = core(plugins);
    let uploads = 0;
    const installPlugin: CoreClient["installPlugin"] = async () => {
      uploads += 1;
      return { ok: true, value: { ...staged, token: `staged-token-000${uploads}` } };
    };
    const confirmPluginInstall: CoreClient["confirmPluginInstall"] = async ({ params: { token } }) => {
      if (token !== "staged-token-0001")
        return { ok: false, error: { kind: "network", message: "Failed to fetch" } };
      const plugin: PluginDto = { ...posters, pending: { kind: "install", version: "2.0.0" } };
      plugins.push(plugin);
      return { ok: true, value: { plugin, effective: "afterRestart" } };
    };
    const { dialog, notices } = show({ ...client, installPlugin, confirmPluginInstall }, [
      { name: "a.fdplug", size: 10 },
    ]);
    const upload = await within(dialog()).findByRole("button", { name: "Install from file…" });
    fireEvent.click(upload);
    const question = () => screen.findByRole("dialog", { name: "Install Posters 2.0.0?" });
    await question();
    // The second one waits until the first is decided.
    fireEvent.click(upload);
    await waitFor(() => expect(uploads).toBe(2));
    fireEvent.click(within(await question()).getByRole("button", { name: "Install" }));
    await waitFor(() => expect(notices).toEqual(["Posters installs after a restart"]));
    fireEvent.click(within(await question()).getByRole("button", { name: "Install" }));
    expect((await within(await question()).findByRole("alert")).textContent).toContain(UNSURE);
    expect(notices).toHaveLength(1);
  });

  it("says only what is known when the same version waited for the restart before", async () => {
    const { client } = core([enabled, { ...posters, pending: { kind: "install", version: "2.0.0" } }]);
    const confirmPluginInstall: CoreClient["confirmPluginInstall"] = async () => ({
      ok: false,
      error: { kind: "network", message: "Failed to fetch" },
    });
    const { dialog, notices } = show({ ...client, confirmPluginInstall }, [{ name: "a.fdplug", size: 10 }]);
    await entry("Posters");
    fireEvent.click(await within(dialog()).findByRole("button", { name: "Install from file…" }));
    const question = await screen.findByRole("dialog", { name: "Install Posters 2.0.0?" });
    fireEvent.click(within(question).getByRole("button", { name: "Install" }));
    expect((await within(question).findByRole("alert")).textContent).toContain(UNSURE);
    expect(notices).toEqual([]);
  });

  /** What the page says of a package whose confirmation fails after `meanwhile` changed the list of the core. */
  async function whenFailed(meanwhile: PluginDto, error: CoreClientError, plugins: PluginDto[] | null = []) {
    const listed = plugins ?? [];
    const { client } = core(listed);
    const { listPlugins } = client;
    let isRead = plugins !== null;
    const { dialog, notices } = show(
      {
        ...client,
        // Without `plugins` the page has no list until the confirmation.
        listPlugins: async (...call) =>
          isRead && listPlugins !== undefined ? listPlugins(...call) : new Promise(() => undefined),
        confirmPluginInstall: async () => {
          isRead = true;
          listed.splice(0, listed.length, meanwhile);
          return { ok: false, error };
        },
      },
      [{ name: "a.fdplug", size: 10 }],
    );
    if (plugins !== null && plugins.length > 0) await entry("Posters");
    fireEvent.click(await within(dialog()).findByRole("button", { name: "Install from file…" }));
    const question = await screen.findByRole("dialog", { name: /Posters/ });
    fireEvent.click(within(question).getByRole("button", { name: "Install" }));
    const alert = async () => (await screen.findByRole("alert")).textContent;
    return { notices, alert };
  }

  it.each([
    ["was not there", []],
    ["was another version", [{ ...posters, version: "1.0.0" }]],
  ])(
    "counts as done when the core started again and the plugin, which %s, is installed",
    async (_what, before) => {
      const { notices } = await whenFailed(posters, GONE, before);
      await waitFor(() => expect(notices).toEqual(["Posters is installed"]));
      expect(screen.queryByRole("alert")).toBeNull();
    },
  );

  it("is failed when that version was installed before", async () => {
    const { notices, alert } = await whenFailed(posters, LOST, [posters]);
    expect(await alert()).toContain("could not be changed");
    expect(notices).toEqual([]);
  });

  it.each([
    ["the core refused it, so another window may have installed that version", REFUSED, []],
    ["no list was there when it was asked about", LOST, null],
  ])("says only what is known when %s", async (_why, error, before) => {
    const { notices, alert } = await whenFailed(waits, error, before);
    const text = await alert();
    expect(text).toContain(UNSURE);
    expect(text).not.toContain("could not be changed");
    expect(notices).toEqual([]);
  });

  /** A core that installs, but loses the answers to all packages after the first, whose answer is `first`. */
  function losing(first: () => ReturnType<CoreClient["confirmPluginInstall"]>, reaches: boolean) {
    const plugins = [enabled];
    let uploads = 0;
    const client: Partial<CoreClient> = {
      ...core(plugins).client,
      installPlugin: async () => {
        uploads += 1;
        return { ok: true, value: { ...staged, token: `staged-token-000${uploads}` } };
      },
      confirmPluginInstall: async ({ params: { token } }) => {
        const isFirst = token === "staged-token-0001";
        if (isFirst || reaches) plugins.push(waits);
        return isFirst ? first() : { ok: false, error: LOST };
      },
      cancelPluginChange: async () => {
        plugins.pop();
        return { ok: true, value: null };
      },
    };
    return { ...show(client, [{ name: "a.fdplug", size: 10 }]), uploads: () => uploads };
  }

  it("counts as done again after the same version was taken back", async () => {
    const answer = async () => ({ ok: true, value: { plugin: waits, effective: "afterRestart" } }) as const;
    const { dialog, notices, go } = losing(answer, true);
    const install = async () => {
      fireEvent.click(await within(dialog()).findByRole("button", { name: "Install from file…" }));
      const question = await screen.findByRole("dialog", { name: "Install Posters 2.0.0?" });
      fireEvent.click(within(question).getByRole("button", { name: "Install" }));
    };
    await install();
    await openPlugin("Posters");
    fireEvent.click(await screen.findByRole("button", { name: "Keep as it is" }));
    go("Plugins");
    await waitFor(() => expect(screen.queryByRole("region", { name: "Posters" })).toBeNull());
    await install();
    await waitFor(() => expect(notices).toHaveLength(2));
    expect(notices[1]).toBe("Posters installs after a restart");
  });

  it("says only what is known when one of the same version that was left is still on its way", async () => {
    const { dialog, notices, uploads } = losing(() => new Promise(() => undefined), false);
    const upload = await within(dialog()).findByRole("button", { name: "Install from file…" });
    const question = () => screen.findByRole("dialog", { name: "Install Posters 2.0.0?" });
    fireEvent.click(upload);
    const first = await question();
    fireEvent.click(upload);
    await waitFor(() => expect(uploads()).toBe(2));
    vi.useFakeTimers();
    try {
      fireEvent.click(within(first).getByRole("button", { name: "Install" }));
      act(() => void vi.advanceTimersByTime(10_000));
    } finally {
      vi.useRealTimers();
    }
    fireEvent.click(within(first).getByRole("button", { name: "Cancel" }));
    fireEvent.click(within(await question()).getByRole("button", { name: "Install" }));
    expect((await within(await question()).findByRole("alert")).textContent).toContain(UNSURE);
    expect(notices).toEqual([]);
  });

  it("uploads the chosen file whatever its name, as fdash goes by the content", async () => {
    const { calls, client } = core([enabled]);
    const { dialog } = show(client, [{ name: "posters.zip", size: 10 }]);
    fireEvent.click(await within(dialog()).findByRole("button", { name: "Install from file…" }));
    await screen.findByRole("dialog", { name: "Install Posters 2.0.0?" });
    expect(calls).toEqual(["upload posters.zip"]);
  });

  it("asks whether to delete a removed plugin's data", async () => {
    const { calls, client } = core([crashed]);
    show(client);
    await openPlugin("Movies");
    fireEvent.click(screen.getByRole("button", { name: "Remove…" }));
    const ask = screen.getByRole("dialog", { name: "Remove Movies?" });
    fireEvent.click(within(ask).getByRole("checkbox", { name: "Also delete its settings and stored data" }));
    fireEvent.click(within(ask).getByRole("button", { name: "Remove" }));
    await waitFor(() => expect(calls).toEqual(["remove movies true"]));
  });

  it("labels pending changes and offers the restart while they wait", async () => {
    const installing: PluginDto = {
      ...crashed,
      status: "disabled",
      pending: { kind: "install", version: "1.0.0" },
    };
    const { calls, client } = core([installing], { ...idle, pendingChanges: true });
    const { dialog } = show(client);
    const notice = await within(dialog()).findByRole("region", {
      name: "Changes take effect after a restart",
    });
    expect(within(dialog()).getByRole("region", { name: "Movies" }).textContent).toContain(
      "Installs after restart",
    );
    fireEvent.click(within(notice).getByRole("button", { name: "After jobs finish" }));
    await waitFor(() => expect(calls).toEqual(["restart afterJobs"]));
  });

  it("offers to cancel a scheduled restart", async () => {
    const scheduled: RestartStateDto = {
      ...idle,
      status: "scheduled",
      mode: "afterJobs",
      requestedAt: 1,
      runningJobs: 2,
    };
    const { calls, client } = core([enabled], scheduled);
    const { dialog } = show(client);
    const notice = await within(dialog()).findByRole("region", {
      name: "Changes take effect after a restart",
    });
    expect(notice.textContent).toContain("2 running");
    fireEvent.click(within(notice).getByRole("button", { name: "Cancel scheduled restart" }));
    await waitFor(() => expect(calls).toEqual(["cancel restart"]));
  });
});
