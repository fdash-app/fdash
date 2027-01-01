import type { Row } from "../listing/listing-view.ts";
import type { BrowseContext } from "./browse-context.ts";
import { opensWithSystem } from "./system-open.ts";
import { viewedFile } from "./viewer-controls.ts";

/**
 * Tap or Enter on a file (owner decision 2026-12-22): a file a VFS provider opens (an archive) is
 * mounted and its root shown. Where the system can open the file (the desktop app, outside an
 * archive) it does, in its default program (ADR-0062). Else the file opens in its default viewer, and a file no viewer
 * opens gets "Open with…", which offers Download. Tap or Enter never downloads silently.
 */
export async function openFile(context: BrowseContext, row: Row): Promise<void> {
  // A link to an archive opens the archive itself where the storage has it, else the link, which the core follows.
  if (await context.mountFile(row.link?.path ?? row.path)) return;
  if (opensWithSystem(context.platform, row.path)) {
    context.openItem?.(row, "open");
    return;
  }
  const { viewers } = context;
  if (viewers === undefined) return;
  if (viewers.count(viewedFile(row)) > 0) viewers.view(viewedFile(row));
  else viewers.chooseViewer(viewedFile(row));
}
