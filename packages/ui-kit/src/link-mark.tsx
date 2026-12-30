import { ArrowUpRight } from "lucide-react";
import type { ReactNode } from "react";

/**
 * An icon with the mark of a link in its lower left corner, as Total Commander has it: a small arrow on a square of its
 * own, so it stands out on any row and is told apart by its shape, not by a colour. Decorative like the icon: the row's
 * description says that it is a link.
 */
export function LinkMarked({ children }: { readonly children: ReactNode }) {
  return (
    <span className="relative inline-flex shrink-0">
      {children}
      <span
        aria-hidden="true"
        data-testid="link-mark"
        className="absolute -bottom-px -left-1 inline-flex size-icon-badge rounded-sm border border-muted-fg bg-surface text-fg"
      >
        <ArrowUpRight className="size-full" strokeWidth={3} />
      </span>
    </span>
  );
}
