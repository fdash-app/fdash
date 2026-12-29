import type { FocusEvent, KeyboardEvent, MouseEvent, ReactNode, Ref } from "react";
import { Banner } from "./banner.tsx";
import { BUTTON_ROW_MARK } from "./button-rows.ts";
import { cn } from "./cn.ts";
import { FOCUS_RINGS_INSIDE } from "./focus-ring.ts";
import { FrameTitle } from "./frame-title.tsx";
import { Glyph, type IconSource } from "./glyph.tsx";
import { HeaderMenuButton } from "./header-menu-button.tsx";
import { type MenuAnchor, pointAnchor } from "./menu.tsx";
import { isMenuKey } from "./menu-key.ts";
import { barClass } from "./path-bar.tsx";
import { DRAG_REGION, HEADER_HEIGHT } from "./window-region.ts";

/** The menu of a tab that has no strip to open it from. */
export interface FrameMenu {
  /** The accessible name of its button. */
  readonly label: string;
  /** What the tab shows. */
  readonly icon: IconSource;
  readonly expanded: boolean;
  readonly onOpen: (anchor: MenuAnchor) => void;
}

export interface ViewerFrameProps {
  /** Where it is: in the panel of its tab, or alone in a window of its own. */
  readonly form: "panel" | "window";
  /** Its panel is the active one (the header is tinted like a path row). */
  readonly active: boolean;
  /** The accessible name: what is shown (the file's name). It is also the heading, unless there is a `titlePlace`. */
  readonly title: string;
  /** The page did not start (its files did not load): the message and Retry, shown above it. */
  readonly failure?: {
    readonly message: string;
    readonly retryLabel: string;
    readonly onRetry: () => void;
  };
  /**
   * Opens from a button at the start of the header, whoever writes the rest of it, by a right click on the header and by the
   * menu key in it. A field keeps the menu of the browser, for its text.
   */
  readonly menu?: FrameMenu | undefined;
  /** Controls of the header. It has no Close: the X of the tab or the window closes the page. */
  readonly tools?: ReactNode;
  /** Takes the place of the heading, for a view that draws the header itself, up to the `tools`: a `ControlBar` with a `FrameTitle`. */
  readonly titlePlace?: Ref<HTMLElement> | undefined;
  /**
   * What is shown wants no header, and has its room. In a window of its own the header stays: the window is moved by it, and the buttons of
   * the system lie over it.
   */
  readonly isBare?: boolean;
  /** The header, where focus goes when the page hands it back (`focusFrameHeader`). */
  readonly headerRef?: Ref<HTMLElement>;
  /** The focus came to one of its controls. */
  readonly onFocus?: () => void;
  /** The focus left it. */
  readonly onBlur?: () => void;
  /** The place of the page, filling what the header leaves (a column's flexible child). */
  readonly children: ReactNode;
}

/** It is a line as the path row is, whatever stands in it; its controls leave a pixel free above and below them, as fields may be among them. */
const PANEL_HEADER = "[--fd-control-height:var(--fd-tool-control-height)]";

/** The header in a window of its own is that window's title bar (ADR-0028). */
const WINDOW_HEADER = cn(
  "flex shrink-0 border-b border-border bg-header-bg",
  // As high as the title bar area, so not there in a browser tab: the title bar's
  // colour, which the box of the OS buttons has too.
  "bg-linear-to-r from-tabs-bg to-tabs-bg bg-no-repeat bg-size-[100%_var(--fd-header-min-height)]",
  HEADER_HEIGHT,
  // Its last button stands beside those of the system. Its name and its free room drag the window, so it needs no place for that.
  "pr-(--fd-titlebar-buttons) pl-(--fd-titlebar-start)",
  DRAG_REGION,
);

/**
 * A plugin's page in a tab (brief 8.7): a header with its name and the `tools`, and the place of the page. It fills
 * the panel of its tab, or a window of its own. It is a region, not a modal dialog, as a modal makes everything
 * outside it unreachable, the page's frame included (ADR-0038).
 *
 * In a window of its own its header is the title bar (ADR-0028): its controls and the title end before the OS
 * buttons, the rest of it drags the window.
 */
export function ViewerFrame(props: ViewerFrameProps) {
  const { form, active, title, tools, titlePlace, isBare = false, failure } = props;
  const { headerRef, onFocus, onBlur, children, menu } = props;
  const left = (event: FocusEvent<HTMLElement>) => {
    if (!event.currentTarget.contains(event.relatedTarget)) onBlur?.();
  };
  return (
    <section
      aria-label={title}
      onFocus={onFocus}
      onBlur={left}
      {...(menu === undefined ? {} : menuHandlers(menu))}
      className={cn("flex h-full min-h-0 min-w-0 flex-col text-fg", form === "window" && "bg-list-bg")}
    >
      {isBare && form === "panel" ? null : (
        <header
          {...BUTTON_ROW_MARK}
          {...(headerRef === undefined ? {} : { ref: headerRef })}
          tabIndex={-1}
          className={cn(
            form === "window" ? WINDOW_HEADER : cn(barClass(active), PANEL_HEADER),
            FOCUS_RINGS_INSIDE,
          )}
        >
          {/* As high as with a button, so it lines up with the path row of the other panel. */}
          <div className="flex min-h-control min-w-0 flex-1 items-center gap-2 px-2">
            {menu === undefined ? null : (
              <HeaderMenuButton
                label={menu.label}
                expanded={menu.expanded}
                onOpen={menu.onOpen}
                className="shrink-0"
              >
                <Glyph source={menu.icon} className="size-(--fd-icon-size)" />
              </HeaderMenuButton>
            )}
            {titlePlace === undefined ? (
              <div className="min-w-0 flex-1">
                <FrameTitle text={title} />
              </div>
            ) : (
              <span ref={titlePlace} className="contents" />
            )}
            {tools}
          </div>
        </header>
      )}
      {failure === undefined ? null : (
        <Banner message={failure.message} actionLabel={failure.retryLabel} onAction={failure.onRetry} />
      )}
      {children}
    </section>
  );
}

/**
 * On the frame and not on its header: what a plugin writes there is put into it from elsewhere, so its events do not come by the header.
 * Those of its popups come here too, and are none of the header.
 */
function menuHandlers(menu: FrameMenu) {
  return {
    onContextMenu: (event: MouseEvent<HTMLElement>) => {
      if (!isOfHeader(event.currentTarget, event.target)) return;
      event.preventDefault();
      menu.onOpen(pointAnchor(event.clientX, event.clientY));
    },
    onKeyDown: (event: KeyboardEvent<HTMLElement>) => {
      const { currentTarget, target } = event;
      if (!isMenuKey(event) || !(target instanceof HTMLElement) || !isOfHeader(currentTarget, target)) return;
      event.preventDefault();
      event.stopPropagation();
      menu.onOpen(target);
    },
  };
}

function isOfHeader(frame: HTMLElement, target: EventTarget): boolean {
  return (
    target instanceof Element &&
    frame.querySelector(":scope > header")?.contains(target) === true &&
    target.closest("input, textarea, [contenteditable]") === null
  );
}

/**
 * Puts the focus on the heading of a frame, for a view that has nothing else for it: nothing there can be pressed, as the user may
 * still hold the Enter that opened it.
 */
export function focusFrameHeading(header: HTMLElement): void {
  // A plugin may write no heading.
  (header.querySelector<HTMLElement>("h2") ?? header).focus();
}

/**
 * Puts the focus on the last control of a frame's header, the one beside the page, or on its heading when it has none. Only for a user
 * who goes there: a view that takes the focus by itself uses {@link focusFrameHeading}.
 */
export function focusFrameHeader(header: HTMLElement): void {
  const last = [...header.querySelectorAll<HTMLElement>("button")].at(-1);
  if (last === undefined) focusFrameHeading(header);
  else last.focus();
}
