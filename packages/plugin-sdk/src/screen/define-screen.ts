import type { ScreenContext, View, ViewWithShortcuts } from "./screen.ts";
import type { ViewerScreenContext } from "./viewer-screen.ts";

interface Definition<Kind extends string, Context> {
  /** `viewer`: it shows a file (`viewerScreen`). */
  readonly kind: Kind;
  readonly open: (context: Context) => View | ViewWithShortcuts | Promise<View | ViewWithShortcuts>;
}

/** A screen of a plugin, for `definePlugin({ screens: { "<id>": ... } })`. */
export type ScreenDefinition =
  Definition<"screen", ScreenContext> | Definition<"viewer", ViewerScreenContext>;

/**
 * A screen that fdash draws. `open` runs once for each opened one: its variables and states are how it is, and it answers the view, with
 * its `shortcuts` when keys do something that no element does.
 * Until it has, fdash says that the screen loads.
 *
 * ```ts
 * export const greeting = screen(async ({ kv }) => {
 *   const name = state(await kv.get("name", ""));
 *   return () => [
 *     ui.textField("Your name").bind(name),
 *     ui.button("Save", () => kv.set("name", name.get()), { style: "primary" }),
 *   ];
 * });
 * ```
 */
export const screen = (open: Definition<"screen", ScreenContext>["open"]): ScreenDefinition => ({
  kind: "screen",
  open,
});

/**
 * The screen of a viewer (plugin API 0.6.3), which shows a file. The manifest names it as the `screen` of one of its `viewers`.
 *
 * ```ts
 * export const notes = viewerScreen(async ({ file, viewer }) => {
 *   let shown = file;
 *   return () => {
 *     const { next } = viewer.around();
 *     return [
 *       ui.text(shown.displayName),
 *       next && ui.button("Next", async () => { shown = await viewer.show(next); }),
 *     ];
 *   };
 * });
 * ```
 */
export const viewerScreen = (
  open: (context: ViewerScreenContext) => View | ViewWithShortcuts | Promise<View | ViewWithShortcuts>,
): ScreenDefinition => ({ kind: "viewer", open });
