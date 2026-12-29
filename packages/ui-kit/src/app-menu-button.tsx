import { AppIcon } from "./app-icon.tsx";
import { HeaderMenuButton } from "./header-menu-button.tsx";

export interface AppMenuButtonProps {
  /** URL of the app icon (the favicon). */
  readonly iconSrc: string;
  /** The app's name: the button's accessible name (the icon's when the name is not shown). */
  readonly label: string;
  /** Shows the name after the icon (a desktop); otherwise the icon and chevron stand alone. */
  readonly showName?: boolean;
  /** Whether the menu it opens is open. */
  readonly expanded: boolean;
  /** Opens the app menu at the button. */
  readonly onOpen: (anchor: HTMLElement) => void;
  /** Something in the menu waits for the user (`MenuItem.attention`): a dot, this its description. */
  readonly attention?: string;
}

/**
 * The logo at the start of the header that opens the app menu (owner decision 2026-12-21): the app
 * icon and optionally the app's name. It fills the width its parent gives it.
 */
export function AppMenuButton({
  iconSrc,
  label,
  showName = false,
  expanded,
  onOpen,
  attention,
}: AppMenuButtonProps) {
  return (
    <HeaderMenuButton expanded={expanded} onOpen={onOpen} attention={attention} className="w-full">
      {/* Named by its content, so the heading around it is named "fdash" too. */}
      {showName ? <AppIcon src={iconSrc} /> : <AppIcon src={iconSrc} label={label} />}
      {showName ? <span className="min-w-0 truncate text-base">{label}</span> : null}
    </HeaderMenuButton>
  );
}
