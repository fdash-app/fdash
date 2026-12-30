/** Where the core runs and what the environment can do natively (brief 18). */
export interface PlatformInfo {
  readonly host: "server" | "desktop";
  readonly capabilities: {
    readonly openWithSystem: boolean;
    readonly revealInOs: boolean;
    readonly dragOut: boolean;
    readonly systemTrash: boolean;
  };
}

/** The web: the core runs on a server, nothing native. */
export const WEB_PLATFORM: PlatformInfo = {
  host: "server",
  capabilities: { openWithSystem: false, revealInOs: false, dragOut: false, systemTrash: false },
};
