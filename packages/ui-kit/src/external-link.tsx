import { ariaKeys } from "./aria-keys.ts";
import { cn } from "./cn.ts";
import { FOCUS_RING } from "./focus-ring.ts";

export interface ExternalLinkProps {
  /** The address it opens, in a new browser tab (or the system browser in the desktop app). */
  readonly href: string;
  /** The visible text. */
  readonly text: string;
  /** The accessible name where the text alone does not say where the link goes. */
  readonly label?: string;
  /** The keys that open it too, in its tooltip and for screen readers. */
  readonly keyShortcuts?: readonly string[];
  readonly className?: string;
}

/**
 * A link to a page outside fdash (the source code, a licence): opens in a new tab and tells that
 * page nothing about fdash (`noopener noreferrer`). Links inside fdash are commands, never links.
 */
export function ExternalLink({ href, text, label, keyShortcuts = [], className }: ExternalLinkProps) {
  const [shortcut] = keyShortcuts;
  return (
    <a
      href={href}
      target="_blank"
      rel="noopener noreferrer"
      {...(label === undefined ? {} : { "aria-label": label })}
      aria-keyshortcuts={ariaKeys(keyShortcuts)}
      {...(shortcut === undefined ? {} : { title: `${label ?? text} (${shortcut})` })}
      className={cn(
        "break-all text-link-fg underline underline-offset-2 rounded-sm hover:no-underline",
        FOCUS_RING,
        className,
      )}
    >
      {text}
    </a>
  );
}
