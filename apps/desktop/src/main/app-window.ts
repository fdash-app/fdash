import { app, BrowserWindow, type BrowserWindowConstructorOptions, dialog, shell } from "electron";
import { APP_URL, isTabWindowUrl } from "./app-url.ts";
import { guardClosing } from "./close-guard.ts";
import { goesWithMain } from "./window-of-tab.ts";

/**
 * The title bar's height (ADR-0028, `env(titlebar-area-height)`): the header is that high plus its
 * bottom line, which the buttons' box would cover. Together a bar of 1.5 units with a mouse (33 px,
 * `--fd-bar-height` of ui-kit), as without the overlay.
 */
const TITLE_BAR_HEIGHT = 32;

export interface AppWindowOptions {
  readonly preload: string;
  readonly desktopVersion: string;
  /** The app uses the system's clipboard for files (ADR-0063). */
  readonly clipboardFiles: boolean;
  /** The window buttons' colours until the page reports its theme's. */
  readonly controls: { readonly color: string; readonly symbolColor: string };
}

/**
 * The main window: the header is the title bar (ADR-0028), the OS draws only its buttons over the
 * right (or, on macOS, left) end; the page runs sandboxed with context isolation and only the
 * preload's bridge. Links to the web open in the default browser; the window never navigates away
 * from the app. When it goes, however it went, so do the windows with its tabs.
 */
export function createAppWindow(options: AppWindowOptions): BrowserWindow {
  const window = new BrowserWindow({ width: 1280, height: 800, ...windowOptions(options) });
  guard(window);
  askBeforeClosing(window, "Close fdash?");
  window.webContents.setWindowOpenHandler(({ url }) => {
    // The page asks for its size; everything else is as in the main window.
    if (isTabWindowUrl(url)) return { action: "allow", overrideBrowserWindowOptions: windowOptions(options) };
    return refuse(url);
  });
  window.webContents.on("did-create-window", (created) => {
    guard(created);
    created.webContents.setWindowOpenHandler(({ url }) => refuse(url));
    // A right click on the strip is for the menu of its tab. Without this the page does not hear of one where the window is dragged.
    created.on("system-context-menu", (event) => event.preventDefault());
    goesWithMain(window, created, askBeforeClosing(created, "Close this window?"));
  });
  void window.loadURL(APP_URL);
  return window;
}

function windowOptions(options: AppWindowOptions): BrowserWindowConstructorOptions {
  return {
    minWidth: 360,
    minHeight: 400,
    show: false,
    title: "fdash",
    backgroundColor: options.controls.color,
    titleBarStyle: "hidden",
    titleBarOverlay: { ...options.controls, height: TITLE_BAR_HEIGHT },
    webPreferences: {
      preload: options.preload,
      sandbox: true,
      contextIsolation: true,
      nodeIntegration: false,
      spellcheck: false,
      additionalArguments: [
        `--fdash-desktop-version=${options.desktopVersion}`,
        ...(options.clipboardFiles ? ["--fdash-clipboard-files"] : []),
      ],
    },
  };
}

/** No window; an address of the web opens in the default browser. */
function refuse(url: string): { readonly action: "deny" } {
  if (url.startsWith("https://") || url.startsWith("http://")) void shell.openExternal(url);
  return { action: "deny" };
}

/** Asks before an unsent text goes with the window. The end of the app asks nobody: its core stops before its windows close. */
function askBeforeClosing(window: BrowserWindow, message: string): () => void {
  const letGo = guardClosing(window, async () => {
    const { response } = await dialog.showMessageBox(window, {
      type: "warning",
      title: "fdash",
      message,
      detail: "What you have typed and not sent is lost.",
      buttons: ["Close", "Stay"],
      defaultId: 1,
      cancelId: 1,
      noLink: true,
    });
    return response === 0;
  });
  app.once("before-quit", letGo);
  window.once("closed", () => app.off("before-quit", letGo));
  return letGo;
}

/** The window never leaves the app, and shows itself when there is something to see. */
function guard(window: BrowserWindow): void {
  window.webContents.on("will-navigate", (event, url) => {
    if (!url.startsWith(APP_URL)) event.preventDefault();
  });
  window.once("ready-to-show", () => window.show());
}
