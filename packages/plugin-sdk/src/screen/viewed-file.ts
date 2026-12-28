import {
  formatSegmentDisplay,
  fromRuntimePath,
  fromRuntimeSegment,
  type ScreenOpening,
} from "@fdash-app/contracts";
import { pluginError } from "../plugin-error.ts";
import { fileKey, taskPath } from "../task-path.ts";
import { AroundFile, type HeardAround } from "./around-file.ts";
import type { ScreenDefinition } from "./define-screen.ts";
import { messageOf } from "./handler-runs.ts";
import type { KeptStates } from "./kept-states.ts";
import type { OpenFiles, OpenScreenFile } from "./open-files.ts";
import { OvertakenError } from "./overtaken-error.ts";
import type { ScreenContext, ViewWithShortcuts } from "./screen.ts";
import type { UiCalls } from "./ui-calls.ts";
import type { FileSteps, Neighbour } from "./viewer-screen.ts";

const OVERTAKEN = "Another file was asked for after this one";

interface Around {
  readonly files: OpenFiles;
  readonly saved: Pick<KeptStates, "restart">;
  readonly calls: UiCalls;
  readonly redraw: () => void;
  /** The button that takes a step takes the next one too, before the first is done. */
  readonly mayRepeat: () => void;
  /** The next drawing is about another file. */
  readonly onStep: () => void;
  readonly log: ScreenContext["log"];
}

const folderKey = (path: OpenScreenFile["path"]) =>
  fileKey({ ...path, segments: path.segments.slice(0, -1) });

/** The file that the screen of a viewer shows, and its steps to others. */
export class ViewedFile implements FileSteps {
  readonly #session: Around;
  #shown: OpenScreenFile;
  readonly #around: AroundFile;
  #isAsked = false;
  /** The step on its way, and what gives it up. */
  #step:
    | { readonly key: string; readonly opened: Promise<OpenScreenFile>; readonly giveUp: () => void }
    | undefined;

  /** `undefined` for a screen that is no viewer's. */
  static of(
    { file, around }: Pick<ScreenOpening, "file" | "around">,
    session: Around,
  ): ViewedFile | undefined {
    if (file === undefined) return undefined;
    const viewed = new ViewedFile(file, session);
    if (around !== undefined) viewed.#around.heard({ path: file.path, ...around });
    return viewed;
  }

  private constructor(
    { path, size, modifiedAt, problem }: NonNullable<ScreenOpening["file"]>,
    session: Around,
  ) {
    const own = taskPath(path);
    const name = own.segments.at(-1) ?? { tag: "text", val: own.rootId };
    this.#session = session;
    this.#shown = session.files.known(own, { name, kind: "file", size, mtimeMs: modifiedAt }, problem);
    this.#around = new AroundFile({
      path: own,
      displayName: formatSegmentDisplay(fromRuntimeSegment(name)),
    });
  }

  get file(): OpenScreenFile {
    return this.#shown;
  }

  readonly around = (): AroundFile => {
    if (!this.#isAsked) this.#ask();
    this.#isAsked = true;
    return this.#around;
  };

  readonly show = (neighbour: Neighbour): Promise<OpenScreenFile> => {
    const key = fileKey(neighbour.path);
    if (folderKey(neighbour.path) !== folderKey(this.#shown.path))
      return Promise.reject(
        pluginError("permissionDenied", "A viewer shows only files of the folder it was opened in"),
      );
    this.#session.mayRepeat();
    if (this.#step?.key === key) return this.#step.opened;
    this.#step?.giveUp();
    this.#step = undefined;
    // At once, so that a second press goes on from there.
    this.#around.step(neighbour);
    if (key === fileKey(this.#shown.path)) {
      // After a jump nothing is known of the files around this one any more.
      this.askAgain();
      return Promise.resolve(this.#shown);
    }
    let giveUp: () => void = () => undefined;
    const isGivenUp = new Promise<never>((_, reject) => {
      giveUp = () => reject(new OvertakenError(OVERTAKEN));
    });
    const opening = this.#session.files.openAnyway(neighbour.path);
    const opened = Promise.race([isGivenUp, opening]).then(
      (file) => {
        if (this.#step !== step) {
          file.close();
          throw new OvertakenError(OVERTAKEN);
        }
        this.#step = undefined;
        this.#stepTo(file);
        return file;
      },
      (error: unknown) => {
        void opening.then((file) => file.close());
        throw error;
      },
    );
    const step = { key, opened, giveUp };
    this.#step = step;
    void opened.then(this.#session.redraw, this.#session.redraw);
    return opened;
  };

  /** The user interface lost what was asked of it, or is another one. */
  askAgain(): void {
    if (this.#isAsked) this.#ask();
  }

  heard(message: HeardAround): void {
    this.#around.heard(message);
  }

  #stepTo(file: OpenScreenFile): void {
    this.#session.files.overtake(this.#shown);
    this.#shown = file;
    this.#session.saved.restart();
    this.#session.onStep();
    this.#tell({ name: "showing", path: fromRuntimePath(file.path) });
  }

  #ask(): void {
    this.#tell({ name: "around" });
  }

  #tell(call: Parameters<UiCalls["call"]>[0]): void {
    this.#session.calls.call(call).catch((error: unknown) => {
      this.#session.log.write("warn", `fdash did not take '${call.name}': ${messageOf(error)}`);
    });
  }
}

/** Runs the author's code for a screen, which gets the file when it is a viewer's, and answers its view. */
export async function openDefinition(
  definition: ScreenDefinition,
  context: ScreenContext,
  viewed: ViewedFile | undefined,
): Promise<ViewWithShortcuts> {
  const answer = await opened(definition, context, viewed);
  const { view, shortcuts } = typeof answer === "function" ? { view: answer, shortcuts: {} } : answer;
  if (typeof view !== "function") throw new Error("A screen has to answer its view, a function");
  return { view, shortcuts };
}

function opened(
  definition: ScreenDefinition,
  context: ScreenContext,
  viewed: ViewedFile | undefined,
): ReturnType<ScreenDefinition["open"]> {
  if (definition.kind === "screen") return definition.open(context);
  if (viewed === undefined) throw new Error("The screen of a viewer was opened without a file");
  // Onto the context itself: a copy would have its `locale` as it is now.
  return definition.open(Object.assign(context, { file: viewed.file, viewer: viewed }));
}
