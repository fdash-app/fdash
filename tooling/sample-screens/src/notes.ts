import { screen, state, ui } from "@fdash-app/plugin-sdk/screen";

/** Keeps every letter as it comes, without a button: nothing may be missing when its tab or the page goes away. */
export const notes = screen(async ({ kv }) => {
  const text = state(await kv.get("notes", ""));
  return () => [
    ui.header([ui.title("Notes")]),
    ui
      .textField("Notes")
      .bind(text)
      .onChange((typed) => kv.set("notes", typed)),
  ];
});
