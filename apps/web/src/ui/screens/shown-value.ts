import type { ScreenView } from "@fdash-app/web-core";

/** What stands in a field: what the user typed until the plugin has answered it, else the plugin's value. */
export const shownValue = <V extends string | boolean>(
  view: ScreenView,
  element: { readonly id: string; readonly value: V },
): V => (view.drafts.get(element.id)?.value ?? element.value) as V;
