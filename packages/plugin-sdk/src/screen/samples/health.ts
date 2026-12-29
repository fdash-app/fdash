import { screen } from "../define-screen.ts";
import { state } from "../state.ts";
import { ui } from "../ui.ts";

const DISKS = [
  { id: "archive", name: "Archive", free: "0 GB", tone: "error", said: "Full" },
  { id: "films", name: "Films", free: "12 GB", tone: "warning", said: "Nearly full" },
  { id: "photos", name: "Photos", free: "870 GB", tone: "success", said: "In order" },
  { id: "music", name: "Music", free: "400 GB", tone: "info", said: "New here" },
  { id: "old", name: "Old", free: "1 GB", tone: "quiet", said: "Not in use" },
] as const;

/** What things mean: a tone wherever one may stand, what counts more than the rest, and what is read out when it changes. */
export const health = screen(() => {
  const isLocked = state(true);
  let current: (typeof DISKS)[number] = DISKS[0];
  let checks = 0;

  return () => [
    ui.header([ui.title("Two disks need you", { tone: "warning" })]),
    ui.bar(
      [
        ui.text(isLocked.get() ? "Read only" : "Open for changes"),
        ui.spacer(),
        ui.checkbox("Locked").bind(isLocked),
      ],
      { label: "Lock", tone: isLocked.get() ? "warning" : "success" },
    ),
    ui.text("Archive takes no more files.", { tone: "error", strong: true }),
    ui.text("Checked at noon.", { tone: "quiet" }),
    ui.table("Disks", DISKS, {
      rowKey: ({ id }) => id,
      columns: [
        {
          title: "Disk",
          value: ({ name, tone }) => ({ text: name, strong: tone === "error" }),
          width: "wide",
        },
        { title: "Free", value: ({ free }) => free, width: "fit" },
        { title: "State", value: ({ said, tone }) => ({ text: said, tone }) },
      ],
    }),
    ui.cards(
      "Which one to look at",
      DISKS.map((disk) => ({
        key: disk.id,
        title: disk.name,
        badge: disk.said,
        badgeTone: disk.tone,
        selected: disk === current,
        onOpen: () => {
          current = disk;
        },
      })),
    ),
    ui.section(
      current.name,
      [
        ui.facts([
          { name: "Free", value: current.free, tone: current.tone },
          { name: "Files", value: "Checked" },
        ]),
      ],
      { tone: current.tone },
    ),
    ui.line(
      [
        ui.text(`${checks} checks`, { announce: true }),
        ui.spacer(),
        ui.button("Check again", () => {
          checks += 1;
        }),
      ],
      { tone: "info" },
    ),
  ];
});
