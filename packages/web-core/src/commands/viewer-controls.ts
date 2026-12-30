import type { VfsPathDto } from "@fdash-app/contracts";
import type { Row } from "../listing/listing-view.ts";
import type { OpenerKind } from "../plugins/viewers.ts";

/**
 * A file a viewer is asked for: where it is, its name, and its revision when known (the content
 * probe's answer is cached per revision, ADR-0034).
 */
export interface ViewedFile {
  readonly path: VfsPathDto;
  readonly name: string;
  readonly size?: number | undefined;
  readonly mtimeMs?: number | undefined;
}

/** A row as the file a viewer is asked for. */
export function viewedFile(row: Row): ViewedFile {
  return { path: row.path, name: row.displayName, size: row.size, mtimeMs: row.mtimeMs };
}

/** What changing what shows the file of a tab needs: a window with one tab has it too. */
export interface TabViewerControls {
  /** How many viewers, or editors, open the file by what is known of its type now; as {@link ViewerControls.count}. */
  count(file: ViewedFile, of?: OpenerKind): number;
  /** Whether a tab shows its file with a viewer or an editor. */
  kindOf(viewerId: string): OpenerKind;
  /** Whether there is an editor at all. Without one nothing of editing is offered (ADR-0061). */
  readonly hasEditors: boolean;
  /**
   * Puts the file's default viewer or editor in the tab, at the same place of the file; asks as "Open with…" does when
   * none opens what the content is.
   */
  switchTo(file: ViewedFile, tabId: string, of: OpenerKind): void;
  /**
   * Asks how to open the file ("Open with…"): every viewer and editor that opens it, by its content first,
   * and Download, also when nothing does (owner decision 2026-12-22). With `tabId` the choice
   * replaces the viewer in that tab, else it opens a tab.
   */
  chooseViewer(file: ViewedFile, tabId?: string): void;
}

/** The app's viewer host as commands reach it (brief 8.7). */
export interface ViewerControls extends TabViewerControls {
  /**
   * How many viewers (`viewersFor`), or editors, open the file by what is known of its type now (its name, or
   * a probe's answer already at hand); 0 disables View, and Edit.
   */
  count(file: ViewedFile, of?: OpenerKind): number;
  /**
   * Opens the file in its default viewer (F3) or editor (F4), its type decided by its content first (the probe,
   * ADR-0034); when none opens that type, asks as "Open with…" does.
   */
  view(file: ViewedFile, of?: OpenerKind): void;
}
