/** What is needed of a window whose page may ask to stay. */
export interface GuardedWindow {
  isDestroyed(): boolean;
  close(): void;
  on(event: "close", listener: () => void): unknown;
  on(event: "session-end", listener: () => void): unknown;
  readonly webContents: {
    on(event: "will-prevent-unload", listener: (event: { preventDefault(): void }) => void): unknown;
  };
}

/**
 * Asks the user before a window closes whose page wants to stay, as it does while something typed is not sent: Electron itself says
 * nothing, and the window would just stay. `ask` answers whether to close. A page that refused to be loaded again is left alone.
 * Returns what lets the window go from now on, whatever its page says: when the app or the Windows session ends, nobody is asked.
 */
export function guardClosing(window: GuardedWindow, ask: () => Promise<boolean>): () => void {
  let isClosing = false;
  let isAsking = false;
  let mayGo = false;
  const letGo = () => {
    mayGo = true;
  };
  const question = async () => {
    isAsking = true;
    try {
      if (!(await ask()) || window.isDestroyed()) return;
    } finally {
      isAsking = false;
    }
    letGo();
    window.close();
  };
  // Comes before the page is asked; a load asks the page without it.
  window.on("close", () => {
    isClosing = true;
  });
  window.on("session-end", letGo);
  window.webContents.on("will-prevent-unload", (event) => {
    if (mayGo) {
      // Electron's meaning: the window closes in spite of its page.
      event.preventDefault();
      return;
    }
    const isAsked = isClosing && !isAsking;
    isClosing = false;
    if (isAsked) void question();
  });
  return letGo;
}
