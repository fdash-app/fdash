import { screen } from "../define-screen.ts";
import { state } from "../state.ts";
import { ui } from "../ui.ts";

/** The smallest useful screen: a value of the store in a field, and a button that saves it. */
export const greeting = screen(async ({ kv }) => {
  const name = state(await kv.get("name", ""));
  return () => [
    ui.textField("Your name").bind(name),
    ui.button("Save", () => kv.set("name", name.get()), { style: "primary" }),
  ];
});
