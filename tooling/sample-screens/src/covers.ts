import { screen, ui } from "@fdash-app/plugin-sdk/screen";

/** Shows what the plugin's one setting is, now and after every change of it. */
export const covers = screen(async ({ settings, onSettingsChanged, openSettings }) => {
  const chosen = async () => (await settings()) as { readonly size: string };
  let { size } = await chosen();
  const read = async () => {
    ({ size } = await chosen());
  };
  onSettingsChanged(read);
  return () => [
    ui.header([ui.title("Covers")]),
    ui.text(size === "large" ? "The covers are large." : "The covers are small."),
    ui.button("Settings", () => openSettings()),
  ];
});
