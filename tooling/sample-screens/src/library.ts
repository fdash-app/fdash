import { type ScreenTask, screen, state, ui } from "@fdash-app/plugin-sdk/screen";
import { IN_ALBUM, shared, type Track, tracksOf } from "./tracks.ts";

type Shown = "all" | "changed" | "unchanged";

/** A long table with groups that is worked in, with the details of a row: what a tag editor needs. */
export const library = screen(({ remembered, startTask }) => {
  const tracks = tracksOf(10_000);
  const folded = new Set<number>();
  const shown = state<Shown>("all");
  const wanted = state("");
  // Where the user puts the border: it stands there again when the screen is opened next.
  const look = remembered({ listWidth: state(67) });
  let current: Track | undefined;
  let isOpen = false;
  let writing: ScreenTask | undefined;
  let isAsked = false;

  const matching = () =>
    tracks.filter(
      ({ title, artist, isChanged }) =>
        (shown.get() === "all" || isChanged === (shown.get() === "changed")) &&
        `${artist} ${title}`.toLowerCase().includes(wanted.get().toLowerCase()),
    );
  const inAlbum = (album: number) => tracks.slice(album * IN_ALBUM, (album + 1) * IN_ALBUM);
  const albums = () =>
    [...Map.groupBy(matching(), ({ album }) => album)].map(([album, rows]) => ({
      key: album,
      title: `Album ${album}`,
      info: `${rows.length} tracks`,
      rows,
      collapsed: folded.has(album),
      onCollapse: (isFolded: boolean) => {
        if (isFolded) folded.add(album);
        else folded.delete(album);
      },
    }));
  const ticked = () => tracks.filter(({ isTicked }) => isTicked);
  function change(track: Track, change: Partial<Track>) {
    Object.assign(track, change, { isChanged: true });
  }

  function step(track: Track, by: number) {
    current = tracks[track.key + by];
  }

  /** What the user changed, step by step; the last one is how it is now. */
  const past: string[] = [];
  const changedOnes = () => JSON.stringify(tracks.filter(({ isChanged }) => isChanged));
  const keep = () => void past.push(changedOnes());
  function undo() {
    past.pop();
    const before = JSON.parse(past.at(-1) ?? "[]") as Track[];
    for (const fresh of tracksOf(tracks.length)) Object.assign(tracks[fresh.key] ?? {}, fresh);
    for (const track of before) Object.assign(tracks[track.key] ?? {}, track);
  }
  keep();

  const close = () => {
    isOpen = false;
  };

  /** The fields of all selected tracks at once. */
  const together = (some: readonly Track[]) => {
    const artists = new Set(some.map(({ artist }) => artist));
    return ui.details(
      `${some.length} tracks`,
      [
        ui
          .textField("Artist", { mixed: artists.size > 1, suggestions: [...artists] })
          .value(artists.size === 1 ? (some[0]?.artist ?? "") : "")
          .onChange((typed) => {
            for (const track of some) change(track, { artist: typed });
            keep();
          }),
        ui
          .textField("Genre")
          .value(shared(some, "genre"))
          .onChange((typed) => {
            for (const track of some) change(track, { genre: typed });
          }),
        ui
          .textField("Year")
          .value(shared(some, "year"))
          .onChange((typed) => {
            for (const track of some) change(track, { year: typed });
          }),
      ],
      close,
      { of: some.map(({ key }) => key), open: isOpen, atLeast: 16 },
    );
  };

  const details = (track: Track) =>
    ui.details(
      track.title,
      [
        ui.image(ui.asset("logo.svg", { dark: "logo-dark.svg" }), "Logo of the sample", {
          size: "line",
        }),
        ui
          .textField("Title")
          .value(track.title)
          .onChange((typed) => change(track, { title: typed })),
        ui
          .textField("Artist")
          .value(track.artist)
          .onChange((typed) => change(track, { artist: typed })),
        ui
          .textField("Genre")
          .value(track.genre)
          .onChange((typed) => change(track, { genre: typed })),
        ui
          .textField("Year")
          .value(track.year)
          .onChange((typed) => change(track, { year: typed })),
        ui
          .numberField("Track", { min: 1, max: 99 })
          .value(track.number)
          .onChange((typed) => change(track, { number: typed })),
        ui.section(
          "File",
          [
            ui.facts([
              { name: "Path", value: track.path },
              { name: "Length", value: track.length, info: "Read from the file" },
              { name: "Title", value: track.title, was: track.isChanged ? `Track ${track.key}` : undefined },
            ]),
          ],
          { collapsed: "auto" },
        ),
        ui.section("The same album", [
          ui.table("Tracks of the album", inAlbum(track.album), {
            rowKey: ({ key }) => key,
            columns: [
              { title: "Title", value: ({ title }) => title, width: "wide" },
              { title: "Track", kind: "number", value: ({ number }) => number },
              { title: "Length", value: ({ length }) => length, width: "fit", narrow: "below" },
            ],
          }),
        ]),
      ],
      close,
      {
        of: track.key,
        actions: [
          ui.button("Previous", () => step(track, -1), { disabled: track.key === 0 }),
          ui.button("Next", () => step(track, 1), { disabled: track.key === tracks.length - 1 }),
        ],
        open: isOpen,
        atLeast: 16,
      },
    );

  return () => {
    const changed = tracks.filter(({ isChanged }) => isChanged).length;
    return [
      ui.header([ui.title("Library")]),
      ui.bar([
        ui
          .filter("Show", {
            all: { label: "All", count: tracks.length },
            changed: { label: "Changed", count: changed, tone: "warning" },
            unchanged: { label: "Unchanged", count: tracks.length - changed },
          })
          .bind(shown),
        ui.textField("Search", { kind: "search" }).bind(wanted),
        ui.menu([
          ui.button("Undo", undo, { shortcut: "undo", disabled: past.length < 2 }),
          ui.button("Fold all", () => {
            for (const { album } of tracks) folded.add(album);
          }),
          ui.button("Unfold all", () => folded.clear(), { show: "never" }),
        ]),
      ]),
      writing && ui.progress(writing),
      ui.row([
        ui.column(
          [
            ui.table(
              "Tracks",
              { groups: albums() },
              {
                rowKey: ({ key }) => key,
                selection: "rows",
                selected: ({ isTicked }) => isTicked,
                onSelect: (rows, isTicked) => {
                  for (const row of rows) row.isTicked = isTicked;
                },
                menu: [
                  ui.button("Forget the track numbers", () => {
                    keep();
                    for (const track of ticked()) change(track, { number: undefined });
                  }),
                ],
                onEdited: () => keep(),
                onCursor: (row) => {
                  current = row;
                },
                onOpen: (row) => {
                  current = row;
                  isOpen = true;
                },
                actions: (row) => [
                  ui.button("Take the name of the file", () => change(row, { title: `${row.key}` })),
                  ui.button("Fail", () => {
                    throw new Error("The file is read-only.");
                  }),
                  ui.button("Forget the title", () => change(row, { title: "" }), {
                    confirm: `Forget the title of ${row.title}?`,
                    style: "danger",
                  }),
                ],
                columns: [
                  {
                    title: "Title",
                    width: "wide",
                    sort: true,
                    value: ({ title, isChanged }) => ({
                      text: title,
                      tone: isChanged ? "success" : undefined,
                    }),
                    onEdit: (row, typed) => {
                      if (typed === "bad") throw new Error("Not this one.");
                      change(row, { title: typed });
                    },
                  },
                  {
                    title: "Artist",
                    narrow: "below",
                    sort: true,
                    value: ({ artist }) => artist,
                    suggestions: ["Artist 0", "Artist 1", "Somebody else"],
                    editable: ({ key }) => key % IN_ALBUM !== 2,
                    onEdit: (row, typed) => change(row, { artist: typed }),
                  },
                  {
                    title: "Track",
                    kind: "number",
                    min: 1,
                    max: 99,
                    narrow: "hide",
                    value: ({ number }) => number,
                    onEdit: (row, typed) => change(row, { number: typed }),
                  },
                  {
                    title: "Length",
                    width: "fit",
                    narrow: "below",
                    value: ({ length }) => ({ text: length, tone: "quiet" }),
                  },
                ],
                empty: { title: "Nothing found", text: "Search for something else, or show all tracks." },
              },
            ),
          ],
          { atLeast: 24 },
        ),
        ui.splitter({ label: "Width of the details" }).bind(look.listWidth),
        ticked().length > 1
          ? together(ticked())
          : current
            ? details(current)
            : ui.column([ui.text("Choose a track to see its details.", { style: "quiet" })], {
                atLeast: 16,
                hides: true,
              }),
      ]),
      isAsked &&
        ui.dialog(
          "Rename the album",
          [
            ui.textField("Name", { info: "The folder stays as it is." }).bind(wanted),
            ui.button("Cancel", () => {
              isAsked = false;
            }),
            ui.button(
              "Rename",
              () => {
                isAsked = false;
              },
              { style: "primary" },
            ),
          ],
          () => {
            isAsked = false;
          },
        ),
      ui.bar([
        ui.text(`${changed} changed, ${ticked().length} ticked`),
        ui.text("Nothing is written before you confirm the plan.", { style: "quiet" }),
        ui.spacer(),
        ui.button("Rename the album", () => {
          isAsked = true;
        }),
        ui.button(
          "Write",
          async () => {
            writing = await startTask("sample-screens.write", { count: changed }, "Writing tags");
            await writing.done;
          },
          { style: "primary", disabled: changed === 0 },
        ),
      ]),
    ];
  };
});
