import { screen } from "../define-screen.ts";
import type { ScreenItem } from "../screen.ts";
import { state } from "../state.ts";
import { ui } from "../ui.ts";

interface Copy {
  /** `fileKey(path)`, made by the task that found it. */
  readonly key: string;
  readonly path: ScreenItem["path"];
  readonly name: string;
  readonly folder: string;
}

/** Files with the same content. Until the user has chosen one to keep, nothing happens to a group. */
interface Group {
  readonly id: string;
  readonly size: string;
  readonly copies: readonly Copy[];
  kept?: string | undefined;
}

type Shown = "open" | "chosen" | "all";

/** A long list to review: how much there is of each kind, details beside the list, the main button always in sight. */
export const duplicates = screen(async ({ files, kv, remembered, runTask, showFile }) => {
  let groups: Group[] = await kv.get("groups", []);
  const shown = state<Shown>("open");
  // Where the user puts the border: it stands there again when the screen is opened next.
  const look = remembered({ listWidth: state(50) });
  let current: Group | undefined;
  let isOpen = false;

  const open = () => groups.filter(({ kept }) => kept === undefined);
  const chosen = () => groups.filter(({ kept }) => kept !== undefined);
  const lists = { open, chosen, all: () => groups };

  async function find() {
    await runTask("duplicates.find", { files }, "Looking for duplicates");
    groups = await kv.get("groups", []);
    current = undefined;
  }

  function keep(group: Group, copy: Copy) {
    group.kept = copy.key;
    current = open()[0] ?? group;
  }

  const details = (group: Group) =>
    ui.details(
      `${group.copies.length} copies, ${group.size}`,
      [
        ui.cards(
          "Which one stays?",
          group.copies.map((copy) => ({
            key: copy.key,
            title: copy.name,
            subtitle: copy.folder,
            selected: copy.key === group.kept,
            onOpen: () => keep(group, copy),
          })),
        ),
        ui.button("Show the first", () => group.copies[0] && showFile(group.copies[0].path)),
      ],
      () => {
        isOpen = false;
      },
      { of: group.id, open: isOpen },
    );

  const tools = ui.menu([ui.button("Look again", find, { show: "never" })]);

  return () => [
    ui.header([ui.title("Duplicates")]),
    ui.bar([
      ui
        .filter("Show", {
          open: { label: "To check", count: open().length, tone: "warning" },
          chosen: { label: "Chosen", count: chosen().length },
          all: { label: "All", count: groups.length },
        })
        .bind(shown),
      tools,
    ]),
    ui.row([
      ui.table("Files with copies", lists[shown.get()](), {
        rowKey: (group) => group.id,
        cursor: current?.id,
        onCursor: (group) => {
          current = group;
        },
        onOpen: (group) => {
          current = group;
          isOpen = true;
        },
        columns: [
          { title: "Name", value: (group) => group.copies[0]?.name, width: "wide" },
          { title: "Copies", kind: "number", value: (group) => group.copies.length, narrow: "below" },
          { title: "Size", value: (group) => group.size, width: "fit", narrow: "hide" },
        ],
        empty: { title: "Nothing to check", actions: [ui.button("Look for copies", find)] },
      }),
      ui.splitter({ label: "Width of the list" }).bind(look.listWidth),
      current && details(current),
      // What stands there until a file is chosen; without room for both the list has all of it.
      !current &&
        ui.column([ui.text("Choose a file to see its copies.", { style: "quiet" })], { hides: true }),
    ]),
    ui.bar([
      ui.text(`${chosen().length} of ${groups.length} chosen`),
      ui.spacer(),
      ui.button(
        "Remove the others",
        () => runTask("duplicates.remove", { groups: chosen() }, "Removing copies"),
        {
          style: "primary",
          disabled: chosen().length === 0,
        },
      ),
    ]),
  ];
});
