import { browserStorage } from "./browser-storage.ts";

let isOn: boolean | undefined;

/** The switch of the trial (ADR-0058), off for everybody who did not set it: `localStorage["fdash.trial.sharedText"] = "1"`. */
export function sharedTextTrial(): boolean {
  isOn ??= browserStorage()?.getItem("fdash.trial.sharedText") === "1";
  return isOn;
}
