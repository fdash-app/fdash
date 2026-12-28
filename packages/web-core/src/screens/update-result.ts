import type { ScreenCall } from "@fdash-app/contracts";

/** What an update asks of fdash, or why the screen it describes cannot be drawn. */
export type UpdateResult =
  | { readonly ok: true; readonly calls: readonly ScreenCall[] }
  | { readonly ok: false; readonly problem: string };
