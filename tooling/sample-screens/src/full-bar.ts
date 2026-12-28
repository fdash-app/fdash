import { screen, ui } from "@fdash-app/plugin-sdk/screen";

/** A menu most of whose actions want to be seen, for the narrowest places. */
export const fullBar = screen(() => {
  let said = "Nothing pressed";
  const say = (what: string) => () => {
    said = what;
  };
  return () => [
    ui.header([ui.title("Full bar")]),
    ui.menu(
      [
        ui.button("Previous", say("Previous"), { show: "always" }),
        ui.button("Next", say("Next"), { show: "always" }),
        ui.button("Compare", say("Compare"), { show: "always" }),
        ui.link("About the library", "https://example.org/library"),
        ui.button("Print", say("Print")),
        ui.button("Write everything down", say("Written"), { style: "primary", show: "always" }),
      ],
      { label: "Tools for the pages" },
    ),
    ui.text(said),
  ];
});
