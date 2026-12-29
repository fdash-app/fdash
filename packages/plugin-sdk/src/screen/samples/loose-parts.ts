import { screen } from "../define-screen.ts";
import { state } from "../state.ts";
import { ui } from "../ui.ts";

/** Parts right where they are needed: controls and texts in a row, a picture and a menu in a line, and a filter that may have no choice yet. */
export const looseParts = screen(() => {
  const name = state("");
  const topic = state("all");
  let topics: Readonly<Record<string, string>> = {};
  let said = "Nothing looked for yet";

  return () => [
    ui.row([
      ui.column([ui.textField("Name").bind(name)], { atLeast: 10.2 }),
      ui
        .checkbox("Only new ones")
        .value(false)
        .onChange(() => undefined),
      ui.button("Look for topics", () => {
        topics = { all: "All", space: "Space", sea: "The sea" };
        said = "2 topics";
      }),
    ]),
    ui.filter("Topic", topics).bind(topic),
    ui.line([
      ui.image(ui.asset("logo.svg", { dark: "logo-dark.svg" }), "", { size: "line" }),
      ui.text(said),
      ui.spacer(),
      ui.menu([
        ui.button("Forget them", () => {
          topics = {};
          said = "Forgotten";
        }),
        ui.link("What a topic is", "https://example.org/topics", { show: "never" }),
      ]),
    ]),
  ];
});
