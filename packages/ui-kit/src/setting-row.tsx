import { type ReactNode, useId, useRef } from "react";
import { Button } from "./button.tsx";
import { cn } from "./cn.ts";
import { FOCUS_RING } from "./focus-ring.ts";
import { IconButton } from "./icon-button.tsx";
import { Icon } from "./icons.tsx";
import { MarkedText, type TextRange } from "./marked-text.tsx";
import { SettingNote, type SettingNoteText } from "./setting-note.tsx";
import { Tag } from "./tag.tsx";

/** What the control of a row takes, so that the row's label names it and its texts describe it. */
export interface SettingControlProps {
  readonly id: string;
  readonly "aria-describedby": string | undefined;
  readonly "aria-invalid": true | undefined;
}

export interface SettingRowProps {
  /** The name of the setting. */
  readonly label: string;
  /** The part of the name a search found. */
  readonly found?: TextRange | undefined;
  /** One line that explains the setting. */
  readonly description?: string | undefined;
  /** Stands in place of the explanation: what the other set of values has ("Everywhere: Compact"). */
  readonly note?: SettingNoteText | undefined;
  /** A word after the name of a setting that differs here ("Phone"). */
  readonly mark?: string | undefined;
  /** The button that puts the setting back; until there is something to put back the texts have its place. */
  readonly reset?: { readonly label: string; readonly onReset: () => void } | undefined;
  /** Why the value is not saved, with a button that tries again when that can help. */
  readonly problem?:
    | { readonly text: string; readonly retry?: { readonly label: string; readonly onRetry: () => void } }
    | undefined;
  /**
   * `one`: a single control in a column of fixed width, named by the label; `choice`: the same for a `Select`, which
   * gets more where its texts need it; `switch`: the same for a `Switch`, which is never below the text;
   * `several`: the row is a group named by the label, and its controls take the room they need, under the text on a
   * narrow screen; `keys`: the same, lower and without an explanation, for long lists.
   */
  readonly controls?: "one" | "choice" | "switch" | "several" | "keys";
  readonly children: ReactNode | ((control: SettingControlProps) => ReactNode);
  /** Shown under the whole row (a question the last change raised). */
  readonly below?: ReactNode;
}

/** A single control. The text takes all the control leaves; alone on its line the control has the whole width. */
const LINE = "flex gap-y-1 min-h-(--fd-setting-row-height) py-1";

const ROWS = {
  one: `${LINE} flex-wrap`,
  choice: `${LINE} flex-wrap`,
  switch: LINE,
  several:
    "grid grid-cols-[minmax(0,1fr)_auto_auto] min-h-(--fd-setting-row-height) py-1 coarse:grid-cols-[minmax(0,1fr)_auto]",
  keys: "grid grid-cols-[minmax(0,1fr)_var(--fd-setting-reset-width)_minmax(0,auto)] min-h-(--fd-setting-keys-height) py-0.5",
} as const;

const CONTROLS = {
  one: "grow basis-(--fd-setting-control-width)",
  choice: "grow basis-auto min-w-(--fd-setting-control-width)",
  switch: "basis-(--fd-setting-control-width)",
  several: "min-w-0 flex-wrap gap-2 coarse:col-span-2 coarse:justify-start",
  keys: "min-w-0 flex-wrap",
} as const;

/**
 * One setting (docs/progress/settings-plan.md): its name and one line of explanation at the left, the control at the
 * right, before it the place of the reset button. The rows of a page line up, as the columns have the same width in
 * all of them. A control that has no room beside the text (a long choice, larger text on a phone) goes below it.
 */
export function SettingRow({ controls = "one", children, ...row }: SettingRowProps) {
  const id = useId();
  const { note, reset } = row;
  const text = note ?? row.description;
  // Both go away when they are pressed, so the focus goes to the row they belong to.
  const element = useRef<HTMLDivElement>(null);
  const andFocusRow = (act: () => void) => () => {
    element.current?.focus();
    act();
  };
  const { onSelect } = note ?? {};
  const described = [
    text === undefined ? undefined : `${id}-text`,
    row.problem === undefined ? undefined : `${id}-problem`,
  ].filter((part) => part !== undefined);
  const describedBy = described.length === 0 ? undefined : described.join(" ");
  const single = controls !== "several" && controls !== "keys";
  const name = <MarkedText text={row.label} found={row.found} />;
  return (
    <div
      ref={element}
      tabIndex={-1}
      className={cn("border-t border-border", FOCUS_RING)}
      {...(single
        ? {}
        : { role: "group", "aria-labelledby": `${id}-label`, "aria-describedby": describedBy })}
    >
      <div className={cn("items-center gap-x-2", ROWS[controls])}>
        <div className={single ? "flex shrink-0 grow-99999 basis-32 items-center gap-x-2" : "contents"}>
          <div className={cn("min-w-0 flex-1", reset === undefined && "col-span-2")}>
            <div className="flex min-w-0 items-center gap-2">
              {single ? (
                <label htmlFor={id} className="min-w-0 wrap-anywhere">
                  {name}
                </label>
              ) : (
                <span id={`${id}-label`} className="min-w-0 wrap-anywhere">
                  {name}
                </span>
              )}
              {row.mark === undefined ? null : <Tag text={row.mark} tone="accent" />}
            </div>
            {text === undefined ? null : (
              <div id={`${id}-text`} className="text-sm wrap-anywhere text-muted-fg">
                {note === undefined ? (
                  row.description
                ) : (
                  <SettingNote
                    {...note}
                    onSelect={onSelect === undefined ? undefined : andFocusRow(onSelect)}
                  />
                )}
              </div>
            )}
          </div>
          {reset === undefined ? null : (
            <div className={cn("flex justify-center", single && "w-(--fd-setting-reset-width) shrink-0")}>
              <IconButton label={reset.label} variant="ghost" onClick={andFocusRow(reset.onReset)}>
                <Icon name="undo" />
              </IconButton>
            </div>
          )}
        </div>
        <div className={cn("flex items-center justify-end gap-1", CONTROLS[controls])}>
          {typeof children === "function"
            ? children({
                id,
                "aria-describedby": describedBy,
                "aria-invalid": row.problem === undefined ? undefined : true,
              })
            : children}
        </div>
      </div>
      {row.problem === undefined ? null : (
        <div role="alert" className="flex flex-wrap items-center gap-2 pb-2 text-sm text-danger">
          <span id={`${id}-problem`} className="min-w-0 wrap-anywhere">
            {row.problem.text}
          </span>
          {row.problem.retry === undefined ? null : (
            <Button size="sm" onClick={row.problem.retry.onRetry}>
              {row.problem.retry.label}
            </Button>
          )}
        </div>
      )}
      {row.below}
    </div>
  );
}

export interface SettingSectionProps {
  /** The visible heading, which names the section. */
  readonly title: string;
  /** At the end of the heading's line (the switch of a plugin's settings). */
  readonly end?: ReactNode;
  readonly children: ReactNode;
}

/** Rows that belong together under a heading. */
export function SettingSection({ title, end, children }: SettingSectionProps) {
  const id = useId();
  return (
    <section aria-labelledby={id} className="pt-4">
      <div className="flex items-end justify-between gap-2 pb-1">
        <h3 id={id} className="m-0 text-sm font-semibold wrap-anywhere text-muted-fg">
          {title}
        </h3>
        {end}
      </div>
      {children}
    </section>
  );
}
