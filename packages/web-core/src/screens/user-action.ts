import type { ScreenUserMessage } from "@fdash-app/contracts";

type Without<M, K extends PropertyKey> = M extends unknown ? Omit<M, K> : never;
type Action = Without<ScreenUserMessage, "n" | "seen">;
/** What the user did, without the numbers that the session adds. Only of what is typed the session keeps more. */
export type UserAction =
  | Exclude<Action, { readonly type: "change" | "edit" | "cursor" }>
  | (Extract<Action, { readonly type: "change" }> & { readonly value: number });
