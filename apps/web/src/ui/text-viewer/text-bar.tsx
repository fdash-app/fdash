import { cn } from "@fdash-app/ui-kit";
import { type PointerEvent, useRef } from "react";
import { useTranslation } from "react-i18next";

export interface TextBarProps {
  readonly isAcross: boolean;
  /** From 0 to 1. */
  readonly position: number;
  /** What the position is called while the thumb is held. */
  readonly label?: string | undefined;
  readonly controls: string;
  readonly onDrag: (position: number) => void;
  readonly onDrop: () => void;
  readonly onPage: (forward: boolean) => void;
}

/** The bar of a text that is not loaded whole: it stands for all of the file, the browser's own would for the loaded part. */
export function TextBar({ isAcross, position, label, controls, onDrag, onDrop, onPage }: TextBarProps) {
  const { t } = useTranslation();
  const thumb = useRef<HTMLDivElement>(null);
  /** How far from the thumb's beginning it is held. */
  const held = useRef<number | null>(null);
  const placeOf = (event: PointerEvent<HTMLElement>) => {
    const bar = event.currentTarget.getBoundingClientRect();
    const box = thumb.current?.getBoundingClientRect() ?? bar;
    return isAcross
      ? { at: event.clientX - bar.left, begin: box.left - bar.left, size: box.width, length: bar.width }
      : { at: event.clientY - bar.top, begin: box.top - bar.top, size: box.height, length: bar.height };
  };
  const pressed = (event: PointerEvent<HTMLElement>) => {
    if (event.button !== 0) return;
    event.preventDefault();
    const { at, begin, size } = placeOf(event);
    if (event.target === event.currentTarget && (at < begin || at > begin + size)) {
      onPage(at > begin);
      return;
    }
    held.current = at - begin;
    event.currentTarget.setPointerCapture(event.pointerId);
  };
  const moved = (event: PointerEvent<HTMLElement>) => {
    if (held.current === null) return;
    const { at, size, length } = placeOf(event);
    onDrag(Math.min(1, Math.max(0, (at - held.current) / Math.max(1, length - size))));
  };
  const dropped = () => {
    if (held.current === null) return;
    held.current = null;
    onDrop();
  };
  const at = `calc((100% - 2.5rem) * ${String(position)})`;
  return (
    // biome-ignore lint/a11y/useFocusableInteractive: no tab stop, as a bar of the browser is none; the keys scroll the text.
    <div
      role="scrollbar"
      aria-label={t(isAcross ? "textViewer.bars.lines" : "textViewer.bars.file")}
      aria-controls={controls}
      aria-orientation={isAcross ? "horizontal" : "vertical"}
      aria-valuemin={0}
      aria-valuemax={100}
      aria-valuenow={Math.round(position * 100)}
      {...(label === undefined ? {} : { "aria-valuetext": label })}
      className={cn(
        "relative touch-none bg-surface border-border",
        isAcross ? "col-start-1 row-start-2 h-3.5 border-t" : "col-start-2 row-start-1 w-3.5 border-l",
      )}
      style={{ "--at": at }}
      onPointerDown={pressed}
      onPointerMove={moved}
      onPointerUp={dropped}
      onPointerCancel={dropped}
    >
      <div
        ref={thumb}
        className={cn(
          "absolute rounded-md bg-muted-fg opacity-60 hover:opacity-100",
          "coarse:before:absolute coarse:before:content-['']",
          isAcross
            ? "inset-y-0.5 left-(--at) w-10 coarse:before:inset-x-0 coarse:before:bottom-0 coarse:before:h-hit"
            : "inset-x-0.5 top-(--at) h-10 coarse:before:inset-y-0 coarse:before:right-0 coarse:before:w-hit",
        )}
      />
      {label === undefined ? null : (
        <div
          className={cn(
            "pointer-events-none absolute rounded-sm border border-border bg-surface px-2.5 py-1.5 whitespace-nowrap",
            isAcross ? "bottom-full left-(--at) mb-3" : "top-(--at) right-full mr-3 coarse:mr-12",
          )}
        >
          {label}
        </div>
      )}
    </div>
  );
}
