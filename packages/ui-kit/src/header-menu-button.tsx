import type { ReactNode } from "react";
import { AttentionDot } from "./attention-dot.tsx";
import { Button } from "./button.tsx";
import { cn } from "./cn.ts";
import { Icon } from "./icons.tsx";
import { useMenuPopup } from "./menu.tsx";

export interface HeaderMenuButtonProps {
  /** What the menu is about: a picture, and a name where it is shown. */
  readonly children: ReactNode;
  /** The accessible name, where the content does not say it. */
  readonly label?: string;
  /** Whether the menu it opens is open. */
  readonly expanded: boolean;
  /** Opens the menu at the button. */
  readonly onOpen: (anchor: HTMLElement) => void;
  /** Something in the menu waits for the user (`MenuItem.attention`): a dot, this its description. */
  readonly attention?: string | undefined;
  readonly className?: string;
}

/**
 * The button at the start of a header that opens the menu of the whole window: what it is about, and a chevron that says a
 * menu opens. The popup it announces follows the input (`useMenuPopup`: a menu, or the sheet of a coarse input).
 */
export function HeaderMenuButton(props: HeaderMenuButtonProps) {
  const { children, label, expanded, onOpen, attention, className } = props;
  const popup = useMenuPopup();
  return (
    <Button
      variant="ghost"
      aria-haspopup={popup}
      aria-expanded={expanded}
      {...(label === undefined ? {} : { "aria-label": label, title: label })}
      {...(attention === undefined ? {} : { "aria-description": attention })}
      onClick={(event) => onOpen(event.currentTarget)}
      className={cn(
        "min-w-0 justify-start gap-1.5 px-1.5 font-semibold aria-expanded:bg-hover-bg",
        className,
      )}
    >
      {children}
      <Icon name="expand" className="size-inline-icon shrink-0 text-muted-fg" />
      {attention === undefined ? null : <AttentionDot />}
    </Button>
  );
}
