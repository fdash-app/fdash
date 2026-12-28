import { screen, ui } from "@fdash-app/plugin-sdk/screen";

/** The same actions in the header, in a bar and alone, each time as a menu of its own. */
export const workbench = screen(() => {
  let said = "Nothing pressed";
  const menu = (label: string) => {
    const say = (what: string) => () => {
      said = `${what} in ${label}`;
    };
    return ui.menu(
      [
        ui.button("Find", say("Find"), { icon: "search" }),
        ui.button("Undo", say("Undo"), { icon: "undo" }),
        ui.button("Copy", say("Copy"), { icon: "copy" }),
        ui.button("Print", say("Print")),
        ui.button("Forget all", say("Forget all")),
        ui.button("Write down", say("Write down")),
        ui.button("Scan", say("Scan"), { style: "primary", show: "always" }),
      ],
      { label },
    );
  };
  return () => [
    ui.header([ui.title("Albums by their year"), ui.spacer(), menu("Header tools")]),
    ui.bar([ui.title("Sorted by their name"), ui.spacer(), menu("Bar tools")]),
    menu("Own tools"),
    ui.text(said),
  ];
});
