import type { PluginDto } from "@fdash-app/contracts";
import { expect, it } from "vitest";
import { DEFAULT_TAB_DEFAULTS } from "../workspace/workspace-state.ts";
import { folderTab } from "./folder/folder-kind.ts";
import { withPage } from "./page/page-kind.ts";
import { tabIconSvg } from "./tab-questions.ts";
import { withViewer } from "./viewer/viewer-kind.ts";

const PLUGINS = [
  {
    id: "board",
    status: "enabled",
    source: "installed",
    commands: [
      { id: "board.sort", iconSvg: "<svg>sort</svg>" },
      { id: "board.open", page: "board.page", iconSvg: "<svg>board</svg>" },
    ],
    fileTypes: [
      { id: "board.note", title: "Note", extensions: [".note"], mimeTypes: [], iconSvg: "<svg>note</svg>" },
    ],
  },
] as unknown as readonly PluginDto[];

const folder = { rootId: "media", segments: ["Movies"] };
const common = { opener: null, state: null };
const viewerOf = (name: string) =>
  withViewer({ ...common, viewerId: "board.show", path: { ...folder, segments: [name] } });
const pageOf = (pageId: string) => withPage({ ...common, pageId, title: "Board", folder, files: null });

it("a tab has the icon of its file's type, or of the command that opens its page", () => {
  expect(tabIconSvg(viewerOf("a.note"), PLUGINS)).toBe("<svg>note</svg>");
  expect(tabIconSvg(viewerOf("a.txt"), PLUGINS)).toBeUndefined();
  expect(tabIconSvg(pageOf("board.page"), PLUGINS)).toBe("<svg>board</svg>");
  expect(tabIconSvg(pageOf("board.other"), PLUGINS)).toBeUndefined();
  expect(tabIconSvg(folderTab(folder, DEFAULT_TAB_DEFAULTS), PLUGINS)).toBeUndefined();
});
