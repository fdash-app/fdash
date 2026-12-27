/**
 * The specs of the text viewer against the trial of ADR-0058, where fdash draws the text itself: `FDASH_E2E_SHARED_TEXT=1`.
 * The core's content security policy does not allow WebAssembly yet, so it is off then.
 */
// biome-ignore lint/style/noProcessEnv: the Playwright config and its workers read the switch from here.
export const SHARED_TEXT = process.env.FDASH_E2E_SHARED_TEXT === "1";
