import type { ScreenTone } from "@fdash-app/contracts";
import type { Tone } from "@fdash-app/ui-kit";
import { useTranslation } from "react-i18next";

/** The tones of the contract with the words that are read out for their signs. `quiet` has no sign. */
export function useTones(): (tone: ScreenTone | undefined) => Tone | undefined {
  const { t } = useTranslation();
  return (kind) =>
    kind === undefined ? undefined : { kind, label: kind === "quiet" ? "" : t(`screens.tone.${kind}`) };
}
