/** What is needed of the main window: the event that it is gone. */
export interface MainWindow {
  once(event: "closed", listener: () => void): unknown;
}

/** What is needed of a window to bring it to the front. */
export interface HiddenWindow {
  isDestroyed(): boolean;
  isMinimized(): boolean;
  restore(): void;
  show(): void;
  focus(): void;
}

/** Shows a window over the others, also one that was minimised. */
export function bringToFront(window: HiddenWindow): void {
  if (window.isDestroyed()) return;
  if (window.isMinimized()) window.restore();
  window.show();
  window.focus();
}

/** What is needed of a window with a tab. */
export interface TabWindow {
  isDestroyed(): boolean;
  close(): void;
}

/**
 * A window with a tab goes with the main one, however that went, and nobody is asked about it: once nobody owns its tab any more,
 * it would stay for good. `letGo`: what `guardClosing` returned for it.
 */
export function goesWithMain(main: MainWindow, tab: TabWindow, letGo: () => void): void {
  main.once("closed", () => {
    letGo();
    if (!tab.isDestroyed()) tab.close();
  });
}
