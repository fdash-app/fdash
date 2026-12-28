import { type ReactNode, useEffect, useLayoutEffect, useRef } from "react";
import { cn } from "./cn.ts";
import { focusIsFree } from "./focus-return.ts";
import { FOCUS_RING_INSET } from "./focus-ring.ts";
import { IconButton } from "./icon-button.tsx";
import { Icon } from "./icons.tsx";

export interface ClosablePanelProps {
  /** The accessible name: what it is for. */
  readonly label: string;
  readonly closeLabel: string;
  readonly onClose: () => void;
  readonly children: ReactNode;
}

/** Controls for one thing, such as a search, that close with a button or Escape and give the focus back to what opened them. */
export function ClosablePanel({ label, closeLabel, onClose, children }: ClosablePanelProps) {
  const panel = useRef<HTMLElement>(null);
  const opener = useRef<Element | null>(null);
  // Before the effect of a field in the panel that takes the focus.
  useLayoutEffect(() => {
    opener.current = panel.current?.ownerDocument.activeElement ?? null;
  }, []);
  useEffect(() => {
    const element = panel.current;
    return () => {
      const before = opener.current;
      if (element !== null && focusIsFree(element) && before instanceof HTMLElement && before.isConnected)
        before.focus({ preventScroll: true });
    };
  }, []);
  return (
    <section
      ref={panel}
      aria-label={label}
      // A small line in it has no surface of its own.
      data-closable=""
      // It takes the focus when a control in it that had it is gone.
      tabIndex={-1}
      onKeyDown={(event) => {
        if (event.key !== "Escape" || event.repeat || event.defaultPrevented) return;
        event.preventDefault();
        event.stopPropagation();
        onClose();
      }}
      className={cn(FOCUS_RING_INSET, "flex min-w-0 items-start bg-surface")}
    >
      <div className="min-w-0 flex-1">{children}</div>
      <div className="flex min-h-bar shrink-0 items-center overflow-clip pr-2">
        <IconButton label={closeLabel} variant="ghost" onClick={onClose}>
          <Icon name="dismiss" />
        </IconButton>
      </div>
    </section>
  );
}
