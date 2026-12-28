import { state, ui, viewerScreen } from "@fdash-app/plugin-sdk/screen";
import { describe, expect, it } from "vitest";
import { ViewerLine } from "./viewer-line.ts";

/** A viewer that writes down what is done to which file. */
async function opened() {
  const done: string[] = [];
  const definition = viewerScreen(({ file, viewer, savedState }) => {
    const { note, comment, year } = savedState({ note: state(""), comment: state(""), year: state(0) });
    let shown = file;
    const did = (what: string) => void done.push(`${shown.displayName} ${what}`);
    return () => {
      const { next } = viewer.around();
      return [
        ui.button("Next", async () => {
          if (next !== undefined) shown = await viewer.show(next);
        }),
        ui.text(shown.displayName),
        ui
          .textField("Note", { onSubmit: () => did(`entered '${note.get()}'`) })
          .value(note.get())
          .onChange((typed) => {
            note.set(typed);
            did(`note '${typed}'`);
          }),
        ui
          .textField("Comment")
          .value(comment.get())
          .onChange((typed) => {
            if (typed.length < 8) throw new Error("Too short");
            comment.set(typed);
            did(`comment '${typed}'`);
          }),
        ui
          .numberField("Year")
          .value(year.get() || undefined)
          .onChange((typed) => {
            year.set(typed ?? 0);
            did(`year ${typed}`);
          }),
        ui.button("Reset", () => did("reset"), note.get() === "" ? {} : { confirm: "Forget the note?" }),
        ui.button("Count", () => did("counted")),
        ui.cards("Cover", [{ key: "1", title: "One", onOpen: () => did("cover 1") }]),
      ];
    };
  });
  const line = await ViewerLine.open(definition);
  return { line, done };
}

/** A user, the web app's session and the SDK's, with every update held back until the test lets it arrive. */
describe("what the user does while a viewer goes to the next file", () => {
  it("runs no Enter on it whose text was for the file before", async () => {
    const { line, done } = await opened();
    line.press("Next");
    await line.work();
    line.type("Note", "about");
    await line.seeOne();
    await line.seeOne();
    line.type("Note", "about a");
    line.enter("Note");
    await line.see();
    expect(done).toEqual([]);
    expect(line.told).toContain("about a");
    expect(line.shown("Note")).toBe("");
  });

  it("runs none that is pressed when the next file shows, either", async () => {
    const { line, done } = await opened();
    line.press("Next");
    await line.work();
    line.type("Note", "about");
    await line.seeOne();
    await line.seeOne();
    line.enter("Note");
    await line.see();
    expect(done).toEqual([]);
    expect(line.told).toContain("about");
    // The next one is for the file that shows.
    line.type("Note", "b");
    line.enter("Note");
    await line.see();
    expect(done).toEqual(["b.txt note 'b'", "b.txt entered 'b'"]);
  });

  it("takes no refused text along, whose reader finds it above the screen", async () => {
    const { line, done } = await opened();
    line.type("Comment", "of a");
    await line.see();
    expect(line.shown("Comment")).toBe("of a");
    line.press("Next");
    await line.see();
    expect(line.shown("Comment")).toBe("");
    expect(line.told).toBe("Comment: of a");
    line.type("Comment", "all about b");
    await line.see();
    expect(done).toEqual(["b.txt comment 'all about b'"]);
    expect(line.told).toBe("Comment: of a");
  });

  it("puts no refused text into it after a crash", async () => {
    const { line } = await opened();
    line.type("Comment", "of a");
    await line.see();
    line.press("Next");
    await line.see();
    await line.crash("b.txt");
    expect(line.shown("Comment")).toBe("");
    expect(line.told).toBe("Comment: of a");
  });

  it("takes what is typed for it where the field held a text that never was sent", async () => {
    const { line, done } = await opened();
    line.type("Year", "19x");
    line.press("Next");
    await line.see();
    expect(line.shown("Year")).toBe("");
    expect(line.told).toBe("Year: 19x");
    line.type("Year", "1965");
    await line.see();
    expect(done).toEqual(["b.txt year 1965"]);
    expect(line.told).toBe("Year: 19x");
  });

  it("counts no yes that was given for the file before, also where the button asks nothing now", async () => {
    const { line, done } = await opened();
    line.type("Note", "about a");
    await line.see();
    done.length = 0;
    line.press("Next");
    await line.work();
    // The question was asked and answered in this drawing.
    line.press("Reset", line.version);
    line.press("Count");
    await line.see();
    expect(done).toEqual(["b.txt counted"]);
  });

  it("tells that such a yes did not count", async () => {
    const { line, done } = await opened();
    line.type("Note", "about a");
    await line.see();
    done.length = 0;
    line.press("Next");
    await line.work();
    line.press("Reset", line.version);
    await line.see();
    expect(done).toEqual([]);
    expect(line.told).toContain("did not count");
    // It asks nothing in this file, so it counts at once.
    line.press("Reset");
    await line.see();
    expect(done).toEqual(["b.txt reset"]);
  });

  it("knows of the step also when the update that said it follows a lost one", async () => {
    const { line, done } = await opened();
    line.type("Note", "about a");
    await line.lose();
    line.press("Next");
    await line.work();
    // The press is answered, and what comes then says `showing`: neither follows what the user has.
    await line.seeOne();
    await line.seeOne();
    done.length = 0;
    await line.crash("b.txt");
    expect(line.shown("Note")).toBe("");
    expect(line.told).toBe("Note: about a");
    expect(done).toEqual([]);
  });

  it("counts no card that was chosen for the file before", async () => {
    const { line, done } = await opened();
    line.press("Next");
    await line.work();
    line.choose("Cover", "1");
    await line.see();
    expect(done).toEqual([]);
    expect(line.told).toContain("did not count");
    line.choose("Cover", "1");
    await line.see();
    expect(done).toEqual(["b.txt cover 1"]);
  });

  it("runs no Enter on it that waited for another record of the file before", async () => {
    const done: string[] = [];
    const definition = viewerScreen(({ file, viewer }) => {
      let shown = file;
      let current = "1";
      return () => {
        const { next } = viewer.around();
        return [
          ui.button("Next", async () => {
            if (next !== undefined) shown = await viewer.show(next);
          }),
          ui.split(
            [
              ui.table("Lines", ["1", "2"], {
                rowKey: (line) => line,
                onCursor: (line) => {
                  current = line;
                },
                columns: [{ title: "Line", value: (line) => line }],
              }),
            ],
            {
              key: current,
              title: current,
              onClose: () => undefined,
              parts: [
                ui
                  .textField("Remark", {
                    onSubmit: () => void done.push(`${shown.displayName} ${current} entered`),
                  })
                  .value("")
                  .onChange((typed) => void done.push(`${shown.displayName} ${current} '${typed}'`)),
              ],
            },
          ),
        ];
      };
    });
    const line = await ViewerLine.open(definition);
    line.press("Next");
    await line.work();
    line.cursorTo("Lines", 1);
    line.type("Remark", "of a");
    line.enter("Remark");
    await line.see();
    expect(done).toEqual([]);
    expect(line.told).toContain("Remark: of a");
  });

  it("moves no border of it that keys began to move in the file before, but one that is the user's", async () => {
    const definition = viewerScreen(({ file, viewer, savedState, remembered }) => {
      const { ofFile } = savedState({ ofFile: state(50) });
      const { ofUser } = remembered({ ofUser: state(50) });
      let shown = file;
      return () => {
        const { next } = viewer.around();
        return [
          ui.button("Next", async () => {
            if (next !== undefined) shown = await viewer.show(next);
          }),
          ui.text(shown.displayName),
          ui.row([ui.column([]), ui.splitter({ label: "Of the file" }).bind(ofFile), ui.column([])]),
          ui.row([
            ui.column([]),
            ui
              .splitter({ label: "Of the user" })
              .bind(ofUser)
              .onChange(() => undefined),
            ui.column([]),
          ]),
        ];
      };
    });
    const line = await ViewerLine.open(definition);
    const borders = ["Of the file", "Of the user"];
    line.press("Next");
    await line.work();
    for (const border of borders) line.moveBorder(border, 55);
    await line.seeOne();
    await line.seeOne();
    for (const border of borders) line.moveBorder(border, 60);
    line.keysEnd();
    await line.see();
    expect(borders.map((border) => line.borderAt(border))).toEqual([50, 60]);
    expect(line.told).toContain("did not count");
    line.moveBorder("Of the file", 65);
    line.keysEnd();
    await line.see();
    expect(line.borderAt("Of the file")).toBe(65);
  });
});
