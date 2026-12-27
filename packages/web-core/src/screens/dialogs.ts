import { elementOf, type ScreenDescription } from "./description.ts";

/** The dialogs that nobody asked for: they came with an update that answers nothing the user pressed. */
export function unaskedDialogs(
  known: ReadonlySet<string>,
  before: ScreenDescription,
  screen: ScreenDescription,
  isAnswer: boolean,
): ReadonlySet<string> {
  // The handler of a button may still be at work after its press was answered.
  const isAwaited =
    isAnswer || [...before.elements.values()].some((one) => one.type === "button" && one.busy === true);
  const dialogs = [...screen.elements.values()].filter(({ type }) => type === "dialog");
  return new Set(
    dialogs.flatMap(({ id }) => {
      const isNew = elementOf(before, id, "dialog") === undefined;
      return (isNew ? !isAwaited : known.has(id)) ? [id] : [];
    }),
  );
}
