import type { DesktopOpenItem, VfsPathDto } from "@fdash-app/contracts";
import { type BrowseContext, opensWithSystem, type Platform, type ViewedFile } from "@fdash-app/web-core";
import type { TFunction } from "i18next";
import { useMemo, useRef } from "react";
import type { PostMessage } from "../shell/use-status-messages.ts";

export interface SystemOpenDeps {
  readonly t: TFunction;
  readonly platform: Pick<Platform, "info" | "openItem">;
  readonly post: PostMessage;
  /** The system has no program for the file: offers the other ways to open it. */
  readonly noProgram?: (file: ViewedFile) => void;
}

/** The system's programs for the files of the list and of "Open with…" (ADR-0062). */
export interface SystemOpening {
  /** Whether the system can open this file. */
  offers(path: VfsPathDto): boolean;
  /** Opens or shows the file and says why it could not. */
  open(file: ViewedFile, how?: DesktopOpenItem["how"]): void;
}

export function useSystemOpen(deps: SystemOpenDeps): SystemOpening {
  const latest = useRef(deps);
  latest.current = deps;
  return useMemo(
    () => ({
      offers: (path) => opensWithSystem(latest.current.platform.info, path),
      open: (file, how = "open") =>
        void latest.current.platform.openItem(file.path, how).then((result) => {
          if (result.ok) return;
          const { t, post, noProgram } = latest.current;
          post(t(`systemOpen.${result.error}`, { name: file.name }), "error");
          if (result.error === "noDefaultProgram") noProgram?.(file);
        }),
    }),
    [],
  );
}

/** The same for the app's window: what "Open with…" asks and what the commands see. */
export function useShellSystemOpen(
  t: TFunction,
  platform: SystemOpenDeps["platform"],
  post: PostMessage,
  context: () => BrowseContext,
) {
  // Without a program for the file the user is asked how to open it instead.
  const noProgram = (file: ViewedFile) => context().viewers?.chooseViewer(file);
  const system = useSystemOpen({ t, platform, post, noProgram });
  const forCommands: Pick<BrowseContext, "platform" | "openItem"> = {
    platform: platform.info,
    openItem: (row, how) => system.open({ path: row.path, name: row.displayName }, how),
  };
  return { ...system, context: forCommands };
}
