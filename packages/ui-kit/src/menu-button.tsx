import { useState } from "react";
import { IconButton } from "./icon-button.tsx";
import { Icon } from "./icons.tsx";
import { Menu, type MenuItem, useMenuPopup } from "./menu.tsx";
import { BAR_MENU } from "./use-bar-focus.ts";

export interface MenuButtonProps {
  /** The name of the button and of its menu. */
  readonly label: string;
  readonly items: readonly MenuItem[];
  /** An item of the menu, or of its submenus. */
  readonly onSelect: (id: string) => void;
}

/** The three dots at the end of a line, with what is not seen there: a popup at the button, a sheet on touch. */
export function MenuButton({ label, items, onSelect }: MenuButtonProps) {
  const [anchor, setAnchor] = useState<HTMLElement | null>(null);
  const popup = useMenuPopup();
  return (
    <>
      <IconButton
        label={label}
        variant="ghost"
        aria-haspopup={popup}
        aria-expanded={anchor !== null}
        {...{ [BAR_MENU]: "" }}
        onClick={(event) => setAnchor(event.currentTarget)}
      >
        <Icon name="more" />
      </IconButton>
      {anchor === null ? null : (
        <Menu
          label={label}
          items={items}
          anchor={anchor}
          onSelect={onSelect}
          onClose={() => setAnchor(null)}
        />
      )}
    </>
  );
}
