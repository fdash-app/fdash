import type { ScreenUserMessage } from "@fdash-app/contracts";
import type { ScreenDescription } from "./description.ts";

type Without<M, K extends PropertyKey> = M extends unknown ? Omit<M, K> : never;
type Action = Without<ScreenUserMessage, "n" | "seen">;
/** What the user did, without the numbers that the session adds. Only of what is typed the session keeps more. */
export type UserAction =
  | Exclude<Action, { readonly type: "change" | "edit" | "cursor" }>
  | (Extract<Action, { readonly type: "change" }> & { readonly value: number });

/** The row of a table that the user selected or opened: the one they end at. */
export function rowActedOn(action: UserAction, { elements }: ScreenDescription): string | undefined {
  if (action.type !== "select" && action.type !== "open") return undefined;
  if (elements.get(action.id)?.type !== "table") return undefined;
  return action.type === "select" ? (action.to ?? action.row) : action.row;
}
