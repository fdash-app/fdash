import { screen, ui } from "@fdash-app/plugin-sdk/screen";

/** A bar whose parts all want to stay in sight, for the narrowest places. */
export const fullBar = screen(() => {
  let said = "Nothing pressed";
  const say = (what: string) => () => {
    said = what;
  };
  return () => [
    ui.bar(
      [
        ui.button("Previous", say("Previous"), { inBar: "always" }),
        ui.button("Next", say("Next"), { inBar: "always" }),
        ui.button("Compare", say("Compare"), { inBar: "always" }),
        ui.link("About the library", "https://example.org/library"),
        ui.button("Print", say("Print")),
        ui.spacer(),
        ui.button("Write everything down", say("Written"), { style: "primary" }),
      ],
      { label: "Tools for the pages" },
    ),
    ui.text(said),
  ];
});
