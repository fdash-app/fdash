import { screen, ui } from "@fdash-app/plugin-sdk/screen";

/** Two pictures stored for the user, whatever they are: whoever opens it stores them first. */
export const pictures = screen(() => () => [
  ui.header([ui.title("Pictures")]),
  ui.image(ui.stored("photo"), "A photo"),
  ui.image(ui.stored("drawing"), "A drawing"),
]);
