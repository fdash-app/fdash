import type { UserSettingsChange } from "@fdash-app/web-core";
import type { TFunction } from "i18next";
import { failureText } from "../errors/error-text.ts";
import type { PostMessage } from "../shell/use-status-messages.ts";
import type { SaveSettings } from "./use-settings.ts";

/** Saves a settings change and says so (or why not). */
export function saveAndSay(t: TFunction, save: SaveSettings, post: PostMessage) {
  return (change: UserSettingsChange, done: string): void =>
    save(change, {
      onSuccess: () => post(done),
      onError: (error) => post(t("settings.failed", { message: failureText(t, error) }), "error"),
    });
}
