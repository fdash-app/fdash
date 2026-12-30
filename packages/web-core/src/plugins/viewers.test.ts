import type { PluginDto, PluginViewerDto } from "@fdash-app/contracts";
import { describe, expect, it } from "vitest";
import { fileTypeTable } from "./file-types.ts";
import { hasEditors, type OpenerKind, openerKindOf, opensByName, viewerById, viewersFor } from "./viewers.ts";

/** A plugin with these viewers, or editors. */
const pluginOf =
  (of: OpenerKind) =>
  (id: string, openers: readonly Partial<PluginViewerDto>[], extra: Partial<PluginDto> = {}): PluginDto => ({
    id,
    name: id,
    version: "1.0.0",
    source: "builtin",
    status: "enabled",
    permissions: { fs: "read", network: [] },
    commands: [],
    [of]: openers.map((viewer, index) => ({
      id: `${id}.v${index}`,
      title: `${id} ${index}`,
      page: "ui/index.html",
      fileTypes: [],
      extensions: [],
      mimeTypes: [],
      mobile: true,
      ...viewer,
    })),
    ...extra,
  });
const plugin = pluginOf("viewers");

const types = fileTypeTable([
  {
    ...plugin("file-types", []),
    fileTypes: [
      { id: "text", title: "Text", extensions: [".log", ".txt"], mimeTypes: [], iconSvg: "<svg/>" },
    ],
  },
]);

const idsOf =
  (of: OpenerKind) =>
  (
    plugins: readonly PluginDto[],
    name: string,
    choices: Record<string, string> = {},
    input: "fine" | "coarse" = "fine",
  ) =>
    viewersFor(plugins, { of, name, input, fileTypes: types, choices }).viewers.map((viewer) => viewer.id);

describe("what is an editor", () => {
  const plugins = [
    pluginOf("viewers")("see", [{ extensions: [".txt"] }]),
    pluginOf("editors")("write", [{ extensions: [".txt"] }]),
  ];

  it("is found beside the viewers, and each list by itself", () => {
    expect(viewerById(plugins, "write.v0", "fine")?.id).toBe("write.v0");
    expect(["see.v0", "write.v0", "gone.v0"].map((id) => openerKindOf(plugins, id))).toEqual([
      "viewers",
      "editors",
      "viewers",
    ]);
    expect(idsOf("viewers")(plugins, "a.txt")).toEqual(["see.v0"]);
    expect(idsOf("editors")(plugins, "a.txt")).toEqual(["write.v0"]);
  });

  it("is there only while a plugin with one is enabled", () => {
    expect([hasEditors(plugins), hasEditors(plugins.slice(0, 1))]).toEqual([true, false]);
    const off = pluginOf("editors")("off", [{}], { status: "disabled" });
    expect(hasEditors([off])).toBe(false);
    expect(openerKindOf([off], "off.v0")).toBe("viewers");
  });
});

describe("viewerById", () => {
  it("finds the viewer of a tab, unless its plugin is off or its page does not fit the input", () => {
    const plugins = [plugin("text", [{}, { mobile: false }]), plugin("off", [{}], { status: "disabled" })];
    const found = (id: string, input: "fine" | "coarse") => viewerById(plugins, id, input)?.id;
    expect(found("text.v1", "fine")).toBe("text.v1");
    expect(found("text.v1", "coarse")).toBeUndefined();
    expect(found("text.v0", "coarse")).toBe("text.v0");
    expect(found("off.v0", "fine")).toBeUndefined();
  });
});

describe.each(["viewers", "editors"] as const)("opensByName for %s", (of) => {
  const plugin = pluginOf(of);
  const ids = idsOf(of);
  it("says what the viewer opens, also when another one is the default or the page is only for a mouse", () => {
    const plugins = [
      plugin("logs", [{ extensions: [".log"] }]),
      plugin("text", [{}, { fileTypes: ["text"], mimeTypes: ["image/*"], mobile: false }]),
    ];
    const opens = opensByName(plugins, "text.v1", types);
    expect(["a.log", "b.TXT", "c.png", "d.bin", "README"].map(opens)).toEqual([
      true,
      true,
      true,
      false,
      false,
    ]);
    expect(opensByName(plugins, "gone", types)("a.log")).toBe(false);
  });

  it("answers for every name as viewersFor does, whatever was asked before", () => {
    const plugins = [plugin("packed", [{ extensions: [".tar.gz", ".png"], mimeTypes: ["text/*"] }])];
    const opens = opensByName(plugins, "packed.v0", types);
    const names = [
      ...["a.gz", "a.tar.gz", "b.TAR.GZ", "b.x.tar.gz", "tar.gz", ".tar.gz", "x.tar.gz.png", "x.tar.png.gz"],
      ...[
        "png",
        ".png",
        "a.png",
        "a..png",
        "a.",
        "a",
        "",
        ".",
        "..",
        "2024.05.01.png",
        "2024.05.01",
        "a.txt",
      ],
    ];
    for (const name of [...names, ...names.toReversed()]) {
      expect([name, opens(name)]).toEqual([name, ids(plugins, name).length > 0]);
    }
  });
});

describe.each(["viewers", "editors"] as const)("viewersFor, the %s", (of) => {
  const plugin = pluginOf(of);
  const ids = idsOf(of);
  it("puts the most specific match first: extension, then MIME type, then file type", () => {
    const plugins = [
      plugin("by-type", [{ fileTypes: ["text"] }]),
      plugin("by-family", [{ mimeTypes: ["text/*"] }]),
      plugin("by-mime", [{ mimeTypes: ["text/plain"] }]),
      plugin("by-ext", [{ extensions: [".txt"] }]),
    ];
    expect(ids(plugins, "notes.txt")).toEqual(["by-ext.v0", "by-mime.v0", "by-family.v0", "by-type.v0"]);
    expect(ids(plugins, "README")).toEqual([]);
  });

  it("prefers a third-party plugin on a tie, then the plugin id", () => {
    const plugins = [
      plugin("b-builtin", [{ extensions: [".txt"] }]),
      plugin("a-builtin", [{ extensions: [".txt"] }]),
      plugin("z-installed", [{ extensions: [".txt"] }], { source: "installed" }),
    ];
    expect(ids(plugins, "a.TXT")).toEqual(["z-installed.v0", "a-builtin.v0", "b-builtin.v0"]);
  });

  it("puts the user's choice for the extension first while that viewer matches", () => {
    const plugins = [plugin("text", [{ extensions: [".txt"] }]), plugin("hex", [{ mimeTypes: ["text/*"] }])];
    const matches = viewersFor(plugins, {
      of,
      name: "a.txt",
      input: "fine",
      fileTypes: types,
      choices: { ".txt": "hex.v0" },
    });
    expect(matches.viewers.map((viewer) => viewer.id)).toEqual(["hex.v0", "text.v0"]);
    expect(matches).toMatchObject({ extension: ".txt", chosen: true });
    expect(ids(plugins, "a.txt", { ".txt": "gone.v0" })).toEqual(["text.v0", "hex.v0"]);
  });
});

describe("viewersFor, what only a viewer can be", () => {
  const plugin = pluginOf("viewers");
  const ids = idsOf("viewers");

  it("leaves out disabled plugins and, on touch input, pages without touch support", () => {
    const plugins = [
      plugin("off", [{ extensions: [".txt"] }], { status: "disabled" }),
      plugin("desk", [{ extensions: [".txt"], mobile: false }]),
      plugin("any", [{ extensions: [".txt"] }]),
    ];
    expect(ids(plugins, "a.txt")).toEqual(["any.v0", "desk.v0"]);
    expect(ids(plugins, "a.txt", {}, "coarse")).toEqual(["any.v0"]);
  });

  it("names the plugin, its version, its page and whether it may read files", () => {
    const [viewer] = viewersFor(
      [plugin("text", [{ extensions: [".txt"] }], { permissions: { fs: "none", network: [] } })],
      {
        name: "a.txt",
        input: "fine",
        fileTypes: types,
        choices: {},
      },
    ).viewers;
    const known = { id: "text.v0", title: "text 0", pluginId: "text" };
    expect(viewer).toEqual({
      ...known,
      page: {
        ...known,
        pluginVersion: "1.0.0",
        page: "ui/index.html",
        readsFiles: false,
        renditions: false,
        settings: false,
        takesFiles: false,
        tasks: false,
        shortcuts: [],
        neighbours: false,
      },
    });
  });

  it("names the screen of one that fdash draws, which suits every input", () => {
    const text: PluginDto = {
      ...plugin("text", []),
      screens: [{ id: "text.show", title: "Text" }],
      viewers: [
        {
          id: "text.v0",
          title: "text 0",
          screen: "text.show",
          fileTypes: [],
          extensions: [".txt"],
          mimeTypes: [],
          mobile: true,
        },
      ],
    };
    const asked = { name: "a.txt", input: "coarse", fileTypes: types, choices: {} } as const;
    const { viewers } = viewersFor([text], asked);
    const screen = {
      id: "text.show",
      title: "Text",
      pluginId: "text",
      pluginName: "text",
      pluginVersion: "1.0.0",
    };
    expect(viewers).toEqual([{ id: "text.v0", title: "text 0", pluginId: "text", screen }]);
    expect(viewersFor([{ ...text, screens: [] }], asked).viewers).toEqual([]);
  });
});
