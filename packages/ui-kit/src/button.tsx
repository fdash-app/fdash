import { Slot } from "@radix-ui/react-slot";
import { cva, type VariantProps } from "class-variance-authority";
import type { ButtonHTMLAttributes, Ref } from "react";
import { cn } from "./cn.ts";
import { FOCUS_RING, FOCUS_RING_GAP } from "./focus-ring.ts";
import { HIT_AREA } from "./hit-area.ts";
import { PRESS_FEEDBACK } from "./press-feedback.ts";
import { NO_DRAG_REGION } from "./window-region.ts";

/** A filled button that is off looks like any other one that is: dark text on a faded accent is hard to read. */
const OFF = "disabled:border-border disabled:bg-surface disabled:text-fg";
const ARIA_OFF = "aria-disabled:border-border aria-disabled:bg-surface aria-disabled:text-fg";

/** Classes of a button by variant and size; also used by toolbar buttons and menu items. */
export const buttonVariants = cva(
  [
    "inline-flex shrink-0 cursor-default items-center justify-center gap-1 rounded-sm border px-2",
    "font-[inherit] text-[length:inherit] leading-snug whitespace-nowrap select-none",
    FOCUS_RING,
    "disabled:pointer-events-none disabled:opacity-50",
    HIT_AREA,
    PRESS_FEEDBACK,
    // Clickable inside the window's title bar (the header, `TitleBar`).
    NO_DRAG_REGION,
  ],
  {
    variants: {
      variant: {
        default: "border-border bg-surface text-fg hover:bg-hover-bg",
        primary: `border-accent bg-accent text-accent-fg hover:bg-accent/90 ${FOCUS_RING_GAP} ${OFF}`,
        danger: `border-danger bg-danger text-danger-fg hover:bg-danger/90 ${FOCUS_RING_GAP} ${OFF}`,
        ghost: "border-transparent bg-transparent text-fg hover:bg-hover-bg",
      },
      size: {
        md: "h-control min-w-control",
        sm: "h-[calc(var(--fd-control-height)*0.8)] px-1",
        icon: "size-control min-w-(--fd-target-min) px-0 [&_svg]:size-(--fd-icon-size)",
        /** A full-width entry of a list of choices (bookmarks, folders); long names wrap. */
        item: "min-h-control w-full justify-start px-2 py-1 text-left whitespace-normal wrap-anywhere",
        /** Fills a cell of a bar (function keys, action bar). */
        bar: "h-control min-w-0 flex-1 rounded-none",
        /**
         * Fills the height of a status line (owner decision 2026-12-21: a low line, its buttons
         * wide rather than tall); the press area is the button itself, at
         * least `--fd-target-min` square (WCAG 2.5.8). A line with a mouse is lower, so there the button's transparent top
         * border reaches over what is above it (`--fd-line-reach`); its background stays in the line.
         */
        line: "h-auto min-h-0 min-w-(--fd-target-min) -mt-(--fd-line-reach) self-stretch rounded-none border-x border-b-0 border-t-(length:--fd-line-reach) bg-clip-padding px-1.5 py-0 after:content-none [&_svg]:size-(--fd-line-icon-size)",
      },
      /** Off for the moment and as always to the eye (`ButtonProps.resting`). */
      resting: { true: "", false: "aria-disabled:opacity-50" },
    },
    compoundVariants: [{ variant: ["primary", "danger"], resting: false, class: ARIA_OFF }],
    defaultVariants: { variant: "default", size: "md", resting: false },
  },
);

export type ButtonVariant = NonNullable<VariantProps<typeof buttonVariants>["variant"]>;
export type ButtonSize = NonNullable<VariantProps<typeof buttonVariants>["size"]>;

export interface ButtonProps extends ButtonHTMLAttributes<HTMLButtonElement> {
  readonly variant?: ButtonVariant;
  readonly size?: ButtonSize;
  /** Renders the single child (for example a link) with the button's classes instead of a `<button>`. */
  readonly asChild?: boolean;
  /** It can do nothing for the moment, for a reason that is told elsewhere: it looks as always and keeps the focus. */
  readonly resting?: boolean;
  readonly ref?: Ref<HTMLButtonElement>;
}

/** A button (shadcn/ui style). `type` defaults to "button", so it never submits a form by accident. */
export function Button({
  variant,
  size,
  asChild = false,
  resting = false,
  className,
  type,
  ...rest
}: ButtonProps) {
  const classes = cn(buttonVariants({ variant, size, resting }), className);
  const props = resting ? { ...rest, "aria-disabled": true } : rest;
  if (asChild) return <Slot className={classes} {...props} />;
  // The variant is also an attribute: a dialog finds its primary action by it (`dialog-primary.ts`).
  return <button type={type ?? "button"} data-variant={variant} className={classes} {...props} />;
}
