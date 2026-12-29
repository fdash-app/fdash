import type { AppToDetached, DetachedToApp } from "@fdash-app/contracts";

/** A window opened for a tab. */
export interface OpenedWindow {
  /**
   * Calls `listener` once when the window is gone, however it went; a reload of the window does not
   * count. Not called after {@link close}.
   */
  onClosed(listener: () => void): void;
  close(): void;
}

/** Windows with one tab detached from the app's window (ADR-0038), as the app's window sees them. */
export interface WindowHost {
  /** Opens the window for a tab; `undefined` when the environment refuses (a blocked pop-up). */
  open(windowId: string): OpenedWindow | undefined;
  post(message: AppToDetached): void;
  /** Only valid messages reach `listener`; returns a function that stops it. */
  onMessage(listener: (message: DetachedToApp) => void): () => void;
  /** Calls `listener` when the app's window is closed or reloaded; returns a function that stops it. */
  onLeave(listener: () => void): () => void;
}

/** The app's window as a detached window sees it. */
export interface WindowOwnerLink {
  /** The id the app's window gave this one. */
  readonly windowId: string;
  post(message: DetachedToApp): void;
  /** Only valid messages for this window reach `listener`; returns a function that stops it. */
  onMessage(listener: (message: AppToDetached) => void): () => void;
  /**
   * Brings the app's window to the front, as far as the environment lets one window do that with another. Call it while
   * the press that wants it still counts.
   */
  showOwner(): void;
  /** Whether the user pressed something in this window a moment ago, so that it may still take them elsewhere. */
  isJustPressed(): boolean;
  /** Closes this window. */
  close(): void;
}
