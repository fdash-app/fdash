import * as RovingFocus from "@radix-ui/react-roving-focus";
import type { KeyboardEvent, MouseEvent, PointerEvent, Ref } from "react";
import { ariaKeys } from "./aria-keys.ts";
import { AttentionDot } from "./attention-dot.tsx";
import { cn } from "./cn.ts";
import { FOCUS_MENU_ITEM, FOCUS_MENU_ITEM_ON_FILL } from "./focus-ring.ts";
import { Glyph } from "./glyph.tsx";
import { HIT_AREA } from "./hit-area.ts";
import { Icon } from "./icons.tsx";
import type { MenuItem } from "./menu-item.ts";
import { PRESS_FEEDBACK } from "./press-feedback.ts";

export interface MenuItemButtonProps {
  readonly item: MenuItem;
  readonly onClick: (event: MouseEvent<HTMLButtonElement>) => void;
  readonly onPointerEnter?: (event: PointerEvent<HTMLButtonElement>) => void;
  readonly onKeyDown?: (event: KeyboardEvent<HTMLButtonElement>) => void;
  /** The item opens a submenu: announced as such, with an arrow after the label. */
  readonly submenu?: { readonly expanded: boolean };
  /** Other items of the menu have a tick or its place; one with nothing before its label begins where theirs do. */
  readonly amongTicks?: boolean;
  readonly ref?: Ref<HTMLButtonElement>;
}

/** One item of a menu: icon, label and shortcut hint, or an arrow for a submenu. */
export function MenuItemButton({
  item,
  onClick,
  onPointerEnter,
  onKeyDown,
  submenu,
  amongTicks = false,
  ref,
}: MenuItemButtonProps) {
  const description = item.attention ?? item.value;
  return (
    <RovingFocus.Item asChild focusable={item.disabled !== true}>
      <button
        ref={ref}
        type="button"
        role={
          item.checked === undefined
            ? "menuitem"
            : item.oneOfSeveral === true
              ? "menuitemradio"
              : "menuitemcheckbox"
        }
        {...(item.checked === undefined ? {} : { "aria-checked": item.checked })}
        // Named by the label alone; the shortcut is announced as a shortcut.
        aria-label={item.label}
        aria-keyshortcuts={ariaKeys(item.shortcut === undefined ? [] : [item.shortcut])}
        {...(description === undefined ? {} : { "aria-description": description })}
        {...(submenu === undefined
          ? {}
          : { "aria-haspopup": "menu" as const, "aria-expanded": submenu.expanded })}
        disabled={item.disabled === true}
        {...(item.resting === true ? { "aria-disabled": true } : {})}
        data-autofocus={item.preferred === true ? "" : undefined}
        data-menu-item-id={item.id}
        onClick={(event) => {
          if (item.resting !== true) onClick(event);
        }}
        {...(onPointerEnter === undefined ? {} : { onPointerEnter })}
        {...(onKeyDown === undefined ? {} : { onKeyDown })}
        className={cn(
          "flex min-h-control w-full cursor-default items-center rounded-sm border-0 bg-transparent px-2",
          "text-left font-[inherit] text-[length:inherit] text-fg wrap-anywhere",
          "hover:bg-hover-bg focus-visible:bg-hover-bg",
          FOCUS_MENU_ITEM,
          "disabled:opacity-50 aria-expanded:bg-hover-bg",
          item.preferred === true && "bg-accent text-accent-fg hover:bg-accent focus-visible:bg-accent",
          item.preferred === true && FOCUS_MENU_ITEM_ON_FILL,
          HIT_AREA,
          PRESS_FEEDBACK,
        )}
      >
        {item.checked === undefined && (!amongTicks || item.icon !== undefined) ? null : (
          <span aria-hidden="true" className="mr-2 flex size-(--fd-icon-size) shrink-0">
            {item.checked === true ? <Icon name="done" className="size-(--fd-icon-size)" /> : null}
          </span>
        )}
        {item.icon === undefined ? null : (
          <span
            aria-hidden="true"
            data-testid="menu-item-icon"
            className={cn("mr-2 flex shrink-0", item.preferred === true ? "text-accent-fg" : "text-muted-fg")}
          >
            <Glyph source={item.icon} className="size-(--fd-icon-size)" />
          </span>
        )}
        <span className="min-w-0 flex-1">{item.label}</span>
        {item.attention === undefined ? null : <AttentionDot className="ml-2" />}
        {item.value === undefined ? null : (
          <span className="min-w-0 truncate pl-4 text-muted-fg" aria-hidden="true">
            {item.value}
          </span>
        )}
        {item.shortcut === undefined ? null : (
          <span className="shrink-0 pl-4 text-meta text-muted-fg coarse:hidden" aria-hidden="true">
            {item.shortcut}
          </span>
        )}
        {submenu === undefined ? null : (
          <span
            aria-hidden="true"
            className={cn("flex shrink-0 text-muted-fg", item.value === undefined ? "pl-4" : "pl-1")}
          >
            <Icon name="submenu" className="size-(--fd-icon-size)" />
          </span>
        )}
      </button>
    </RovingFocus.Item>
  );
}
