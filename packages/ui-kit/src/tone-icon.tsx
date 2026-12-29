import { cn } from "./cn.ts";
import { Icon, type IconName } from "./icons.tsx";

/** `quiet`: it needs nobody. */
export type ToneKind = "info" | "success" | "warning" | "error" | "quiet";

/** What something means, and what a screen reader says for its sign: colours and signs alone reach only who sees them. */
export interface Tone {
  readonly kind: ToneKind;
  readonly label: string;
}

const LOOK: Readonly<Record<ToneKind, { readonly text: string; readonly icon?: IconName }>> = {
  info: { text: "text-tone-info", icon: "info" },
  success: { text: "text-tone-success", icon: "success" },
  warning: { text: "text-tone-warning", icon: "warning" },
  error: { text: "text-tone-error", icon: "error" },
  quiet: { text: "text-muted-fg" },
};

/** The colour of a text with a tone; the sign beside it is a {@link ToneIcon}. */
export const toneText = (tone: Pick<Tone, "kind"> | undefined): string | undefined =>
  tone === undefined ? undefined : LOOK[tone.kind].text;

export const hasSign = (tone: Tone | undefined): boolean =>
  tone !== undefined && LOOK[tone.kind].icon !== undefined;

/**
 * The sign of a tone, as big as the text beside it and read out before it. It takes the height of one line of that text and stands in the middle of it,
 * so in a row of things (`items-start` or `items-center`) and in a running text alike it is level with the text, with its first line where it has more. `inText`: it begins a running text and keeps its own distance,
 * so that a text without a sign begins with no space.
 */
export function ToneIcon({
  tone,
  inText = false,
}: {
  readonly tone: Tone | undefined;
  readonly inText?: boolean;
}) {
  const icon = tone === undefined ? undefined : LOOK[tone.kind].icon;
  if (tone === undefined || icon === undefined) return null;
  return (
    <span
      role="img"
      aria-label={tone.label}
      className={cn("inline-flex h-lh shrink-0 items-center align-top", inText && "me-1", toneText(tone))}
    >
      <Icon name={icon} className="size-(--fd-inline-icon-size)" />
    </span>
  );
}
