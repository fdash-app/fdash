import { type ReactNode, useEffect, useRef } from "react";
import { cn } from "./cn.ts";
import type { MenuItem } from "./menu.tsx";
import { MenuButton } from "./menu-button.tsx";
import { BAR_ITEM, BAR_MENU, useBarFocus } from "./use-bar-focus.ts";
import { type DecideFitting, useFitting } from "./use-fitting.ts";
import { NO_DRAG_REGION } from "./window-region.ts";

export interface FittedMenuItem {
  readonly id: string;
  /** How it is seen. */
  readonly content: ReactNode;
  /** What stands for it behind the dots. */
  readonly menu: Omit<MenuItem, "id">;
  /** `always` seen, or `never` but behind the dots; without it while there is room. */
  readonly show?: "always" | "never";
  /** Behind the dots a line stands between two groups. */
  readonly group?: number;
}

export interface FittedMenuProps {
  /** Its accessible name, where a screen has several. */
  readonly label?: string;
  /** The name of the dots. */
  readonly moreLabel: string;
  readonly items: readonly FittedMenuItem[];
  /** An item behind the dots, or one of its options. */
  readonly onMenuSelect: (id: string) => void;
  readonly fits: DecideFitting;
  /** Whether an item behind the dots wants the focus now; the dots get it, as the item stands behind them. */
  readonly takesFocus?: (id: string) => boolean;
}

/**
 * It is as wide as what is seen of it; while its bar is measured, as wide as it may get there (`useFitting`). With touch its
 * icons stand as far apart as a finger hits them, as in the row with the path.
 */
const LINE_OF_ITEMS =
  "flex min-w-0 shrink-1 basis-(--taken) in-data-measuring:max-w-(--whole) in-data-measuring:grow-1000000000 in-data-measuring:basis-(--least) items-center justify-(--menu-justify) gap-x-2 gap-y-[calc(2*var(--fd-bar-pad-y))] [flex-wrap:var(--menu-wrap,wrap)] coarse:gap-x-[max(--spacing(2),calc(var(--fd-hit-area)-var(--fd-control-height)))]";

/**
 * Actions in one line that decides which of them are seen in the room it is given; the others stand behind three dots at its end. It
 * stands in a `ControlBar`, whose room it measures; anywhere else it knows no room but its own and may hide too much. It takes
 * its room before the texts in the bar, so those are cut first, down to their least width, and never more than what is seen
 * of it. When even those that are always seen do not fit, they take a second line.
 */
export function FittedMenu(props: FittedMenuProps) {
  const { label, moreLabel, items, onMenuSelect, fits, takesFocus } = props;
  const line = useRef<HTMLDivElement>(null);
  const { shown, whole, least, taken } = useFitting(line, items, fits);
  const focus = useBarFocus(line);
  const behind = items.filter((_, at) => !shown.has(at));
  // After every drawing, as a wish draws again.
  useEffect(() => {
    if (behind.some(({ id }) => takesFocus?.(id) === true))
      line.current?.querySelector<HTMLElement>(`[${BAR_MENU}]`)?.focus();
  });
  return (
    <div
      ref={line}
      {...(label === undefined ? {} : { role: "group", "aria-label": label })}
      className={LINE_OF_ITEMS}
      style={{ "--whole": inPx(whole), "--least": inPx(least), "--taken": inPx(taken) }}
      {...focus}
    >
      {items.map(({ id, content }, at) =>
        shown.has(at) ? (
          <span
            key={id}
            data-bar-item={at}
            {...{ [BAR_ITEM]: id }}
            className={cn("flex shrink-0", NO_DRAG_REGION)}
          >
            {content}
          </span>
        ) : null,
      )}
      {behind.length === 0 ? null : (
        <span data-bar-more="" className="flex shrink-0">
          <MenuButton
            label={label ?? moreLabel}
            items={behind.map(({ id, menu, group }, at) => ({
              id,
              ...menu,
              ...(at > 0 && behind[at - 1]?.group !== group ? { separatorBefore: true } : {}),
            }))}
            onSelect={onMenuSelect}
          />
        </span>
      )}
    </div>
  );
}

const inPx = (width: number | undefined) => (width === undefined ? undefined : `${width}px`);
