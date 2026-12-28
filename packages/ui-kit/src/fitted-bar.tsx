import { Fragment, type ReactNode, useRef, useState } from "react";
import { cn } from "./cn.ts";
import { IconButton } from "./icon-button.tsx";
import { Icon } from "./icons.tsx";
import { Menu, type MenuItem, useMenuPopup } from "./menu.tsx";
import { BAR_ITEM, BAR_MENU, useBarFocus } from "./use-bar-focus.ts";
import { type DecideFitting, type FittedItem, useFitting } from "./use-fitting.ts";

export interface FittedBarItem extends Pick<FittedItem, "id" | "menu" | "rare" | "leaves"> {
  readonly content: ReactNode;
  readonly menu?: Omit<MenuItem, "id">;
  /**
   * `field`: it gets narrower first, down to its least width, and below that only when nothing else can go. `choice`: a drop-down list, as wide as it is. Both are hit over the whole
   * height of the bar. `text`: it is cut with dots. `rest`: nothing but the room that is left.
   */
  readonly takes?: "field" | "choice" | "text" | "rest";
}

export interface FittedBarProps {
  /** The accessible name of the bar. */
  readonly label: string;
  readonly items: readonly FittedBarItem[];
  readonly menuLabel: string;
  /** An item of the menu, or of its submenus. */
  readonly onMenuSelect: (id: string) => void;
  readonly fits: DecideFitting;
}

const FULL_HEIGHT = "-my-bar-pad block py-bar-pad";
const TAKES = {
  choice: cn(FULL_HEIGHT, "max-w-full min-w-0 shrink-0"),
  field: cn(FULL_HEIGHT, "max-w-(--fd-bar-field-most) min-w-0 shrink grow basis-(--fd-bar-field-least)"),
  // Long before a field gets less than its least.
  text: "min-w-0 shrink-100 truncate",
  rest: "min-w-0 flex-1",
};

/**
 * One line of controls, always in one row as high as a bar of fdash. Those without room go into a menu that stands where the first of
 * them to go stood, so it keeps its place when more follow. The menu always has its room.
 */
export function FittedBar({ label, items, menuLabel, onMenuSelect, fits }: FittedBarProps) {
  const bar = useRef<HTMLDivElement>(null);
  const fitted = items.map(({ id, menu, rare, leaves, takes }) => ({
    id,
    menu,
    grows: takes === "field" || takes === "rest",
    isCut: takes === "text",
    ...(rare === true ? { rare } : {}),
    ...(leaves === undefined ? {} : { leaves }),
  }));
  const shown = useFitting(bar, fitted, fits);
  const focus = useBarFocus(bar);
  const inMenu = items.filter(
    (item, at) => item.menu !== undefined && (item.rare === true || !shown.has(at)),
  );
  const place = inMenu.at(-1);
  return (
    // biome-ignore lint/a11y/useSemanticElements: a group of controls of any kind; a fieldset would add a legend.
    <div
      ref={bar}
      role="group"
      aria-label={label}
      className="flex min-h-bar min-w-0 items-center gap-2 py-bar-pad"
      {...focus}
    >
      {items.map((item, at) => {
        const { takes } = item;
        // A tap above or below a field is one on it, as its label is.
        const Holder = takes === "field" || takes === "choice" ? "label" : "span";
        return (
          <Fragment key={item.id}>
            {inMenu.includes(item) ? null : (
              <Holder
                data-bar-item={at}
                {...{ [BAR_ITEM]: item.id }}
                className={takes === undefined ? "flex max-w-full min-w-0 shrink-0" : TAKES[takes]}
              >
                {item.content}
              </Holder>
            )}
            {item === place ? <BarMenu label={menuLabel} items={inMenu} onSelect={onMenuSelect} /> : null}
          </Fragment>
        );
      })}
    </div>
  );
}

function BarMenu(props: {
  readonly label: string;
  readonly items: readonly FittedBarItem[];
  readonly onSelect: (id: string) => void;
}) {
  const { label, items, onSelect } = props;
  const [anchor, setAnchor] = useState<HTMLElement | null>(null);
  const popup = useMenuPopup();
  return (
    <>
      <IconButton
        label={label}
        variant="ghost"
        {...{ [BAR_MENU]: "" }}
        aria-haspopup={popup}
        aria-expanded={anchor !== null}
        onClick={(event) => setAnchor(event.currentTarget)}
      >
        <Icon name="more" />
      </IconButton>
      {anchor === null ? null : (
        <Menu
          label={label}
          items={items.flatMap(({ id, menu }) => (menu === undefined ? [] : [{ id, ...menu }]))}
          anchor={anchor}
          onSelect={onSelect}
          onClose={() => setAnchor(null)}
        />
      )}
    </>
  );
}
