import { cn } from "./cn.ts";
import { Icon, type IconName } from "./icons.tsx";

/** What a text means. `quiet`: it needs nobody. */
export type Tone = "info" | "success" | "warning" | "error" | "quiet";

const LOOK: Readonly<Record<Tone, { readonly text: string; readonly icon?: IconName }>> = {
  info: { text: "text-tone-info", icon: "info" },
  success: { text: "text-tone-success", icon: "success" },
  warning: { text: "text-tone-warning", icon: "warning" },
  error: { text: "text-tone-error", icon: "error" },
  quiet: { text: "text-muted-fg" },
};

/** The colour of a text with a tone; the sign beside it is a {@link ToneIcon}, as not everybody sees colours. */
export const toneText = (tone: Tone | undefined): string | undefined =>
  tone === undefined ? undefined : LOOK[tone].text;

/**
 * The sign of a tone, as big as the text beside it. `label` is read out where the text alone does not say it. `inText`: it begins a
 * running text and keeps its own distance, so that a text without a sign begins with no space.
 */
export function ToneIcon({
  tone,
  label,
  inText = false,
}: {
  readonly tone: Tone | undefined;
  readonly label?: string;
  readonly inText?: boolean;
}) {
  const icon = tone === undefined ? undefined : LOOK[tone].icon;
  if (tone === undefined || icon === undefined) return null;
  return (
    <span
      {...(label === undefined ? { "aria-hidden": true } : { role: "img", "aria-label": label })}
      className={cn("inline-flex shrink-0", inText && "me-1", LOOK[tone].text)}
    >
      <Icon name={icon} className="size-(--fd-inline-icon-size)" />
    </span>
  );
}
