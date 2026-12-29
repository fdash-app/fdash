/**
 * How a command looks now (ADR-0025): its title and icon, from the first of its `variants` whose
 * when clause holds, else its own. The one resolver behind menus, More, the bars, the header,
 * tooltips and accessible names; components draw what it returns. The id and the keys stay the
 * same whatever the variant.
 */
import { evaluateWhen, parseWhen, type WhenExpression, type WhenLookup } from "@fdash-app/contracts";
import { type CommandIcon, GENERIC_COMMAND_ICON } from "./command-icons.ts";

/** A title and icon a command takes while `when` holds (a toggle reads "Hide …" while on). */
export interface CommandVariant {
  readonly when: WhenExpression;
  /** i18next key of the title (built-in commands). */
  readonly titleKey?: string;
  /** A title shown as it is (a plugin's command). */
  readonly title?: string;
  readonly icon?: CommandIcon;
  /** A plugin's own icon: sanitised SVG markup (ADR-0026). */
  readonly iconSvg?: string;
}

/** What a command shows; `title` wins over `titleKey`, `iconSvg` over `icon`. */
export interface CommandLook {
  readonly titleKey: string;
  readonly title?: string;
  readonly icon: CommandIcon;
  readonly iconSvg?: string;
  /** The command comes from a plugin: its icon carries the plugin badge. */
  readonly fromPlugin: boolean;
  /** The title inside the submenu of the command's category (`shortLook`); none: the same as outside. */
  readonly short?: Pick<CommandLook, "titleKey" | "title">;
}

/** The parts of a command its look comes from. */
export interface LookSource {
  readonly titleKey: string;
  readonly title?: string;
  readonly icon?: CommandIcon;
  readonly iconSvg?: string;
  readonly fromPlugin?: boolean;
  readonly variants?: readonly CommandVariant[];
  readonly shortTitleKey?: string;
  readonly shortTitle?: string;
}

/**
 * A variant of a built-in command, its clause parsed once. A clause that does not parse is a bug
 * in fdash's own code, so it throws when the module loads.
 */
export function variant(when: string, look: Omit<CommandVariant, "when">): CommandVariant {
  const parsed = parseWhen(when);
  if (!parsed.ok) throw new Error(`Invalid when clause '${when}': ${parsed.error.message}`);
  return { when: parsed.value, ...look };
}

/**
 * The command's look now: the first variant whose clause holds in `lookup`, its missing parts
 * from the command. Without `lookup` (lists of every command, such as the shortcuts page) the
 * command's own look.
 */
export function commandLook(
  command: LookSource | undefined,
  fallbackId: string,
  lookup?: WhenLookup,
): CommandLook {
  if (command === undefined) {
    return { titleKey: fallbackId, title: fallbackId, icon: GENERIC_COMMAND_ICON, fromPlugin: false };
  }
  const chosen =
    lookup === undefined
      ? undefined
      : command.variants?.find((candidate) => evaluateWhen(candidate.when, lookup));
  const titleKey = chosen?.titleKey ?? command.titleKey;
  const title = chosen?.title ?? (chosen?.titleKey === undefined ? command.title : undefined);
  const iconSvg = chosen?.iconSvg ?? (chosen?.icon === undefined ? command.iconSvg : undefined);
  return {
    titleKey,
    ...(title === undefined ? {} : { title }),
    icon: chosen?.icon ?? command.icon ?? GENERIC_COMMAND_ICON,
    ...(iconSvg === undefined ? {} : { iconSvg }),
    fromPlugin: command.fromPlugin === true,
    ...shortOf(command, chosen),
  };
}

/** A short title stands for the command's own title, not for one a variant gives. */
function shortOf(command: LookSource, chosen: CommandVariant | undefined): Pick<CommandLook, "short"> {
  if (chosen?.title !== undefined || chosen?.titleKey !== undefined) return {};
  const { shortTitle, shortTitleKey } = command;
  if (shortTitle !== undefined) return { short: { titleKey: command.titleKey, title: shortTitle } };
  return shortTitleKey === undefined ? {} : { short: { titleKey: shortTitleKey } };
}

/** The look inside the submenu of the command's category: with its short title, if it has one. */
export function shortLook({ short, ...look }: CommandLook): CommandLook {
  if (short === undefined) return look;
  const { title: _whole, ...rest } = look;
  return { ...rest, ...short };
}

/** The title a look shows: its own `title`, else its `titleKey` translated. */
export function lookTitle(translate: (key: string) => string, look: CommandLook): string {
  return look.title ?? translate(look.titleKey);
}
