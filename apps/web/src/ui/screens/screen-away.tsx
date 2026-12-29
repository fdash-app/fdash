import { Button, Notice, StatusMessage } from "@fdash-app/ui-kit";
import type { ScreenClient, ScreenPhase } from "@fdash-app/web-core";
import { type ReactNode, useEffect, useState } from "react";
import { useTranslation } from "react-i18next";
import { useHasLasted } from "../../features/use-has-lasted.ts";
import { useTones } from "./use-tones.ts";

type Ended = Extract<ScreenPhase, { kind: "ended" }>;

/** What is over sooner is not worth words. */
const WORDS_AFTER_MS = 1_000;
/** Words that stay longer get a place of their own, so that they cover nothing for good. */
const WORDS_BELOW_AFTER_MS = 5_000;

/** How a screen is, as far as it is worth words. */
export function useAway(phase: ScreenPhase, isReached: boolean) {
  const isOpening = phase.kind === "opening";
  const [isAsked, setAsked] = useState(false);
  const isLate = useHasLasted(isOpening, WORDS_AFTER_MS) || (isOpening && isAsked);
  const isCut = useHasLasted(!isReached, WORDS_AFTER_MS);
  const isLong = useHasLasted(isOpening || !isReached, WORDS_BELOW_AFTER_MS);
  const isAway = phase.kind !== "open" || isCut;
  useEffect(() => {
    if (!isAway) setAsked(false);
  }, [isAway]);
  return {
    isLate,
    isCut,
    isAway,
    /** What fdash says stands below the drawing, not over its end. */
    isBelow: phase.kind === "ended" || isLong,
    /** The user did something that cannot be taken now: the words come at once. */
    sayNow: () => setAsked(true),
  };
}

/** What fdash says while the plugin of a drawn screen is away, if anything. */
export function awayWords(
  { isLate, isCut }: Pick<ReturnType<typeof useAway>, "isLate" | "isCut">,
  phase: ScreenPhase,
  client: ScreenClient,
): ReactNode {
  if (phase.kind === "ended") return <EndedWords phase={phase} client={client} />;
  return isCut || isLate ? <AwayWords isCut={isCut} /> : null;
}

function AwayWords({ isCut }: { readonly isCut: boolean }) {
  const { t } = useTranslation();
  const tone = useTones();
  return <Notice tone={tone("info")} text={t(isCut ? "screens.cut" : "screens.startsAgain")} />;
}

function EndedWords({ phase, client }: { readonly phase: Ended; readonly client: ScreenClient }) {
  const { t } = useTranslation();
  const tone = useTones();
  const lines = [t("screens.ended"), phase.error?.message ?? ""].filter((line) => line !== "");
  return (
    <Notice
      tone={tone("error")}
      text={lines.join("\n")}
      actions={<EndedButtons phase={phase} client={client} />}
    />
  );
}

function EndedButtons({
  phase,
  client,
  isAlone = false,
}: {
  readonly phase: Ended;
  readonly client: ScreenClient | undefined;
  /** No drawing beside them has a main button of its own. */
  readonly isAlone?: boolean;
}) {
  const { t } = useTranslation();
  const retry = (button: HTMLElement, isAnew: boolean) => {
    // The button goes, and with it the focus: the screen or the dialog around it has it then.
    button.closest<HTMLElement>("[tabindex='-1']")?.focus();
    client?.retry(isAnew);
  };
  return (
    <>
      <Button
        variant={isAlone ? "primary" : "default"}
        onClick={(event) => retry(event.currentTarget, false)}
      >
        {t("screens.retry")}
      </Button>
      {phase.mayBeginAnew ? (
        <Button onClick={(event) => retry(event.currentTarget, true)}>{t("screens.beginAnew")}</Button>
      ) : null}
    </>
  );
}

/** In place of a screen that was never drawn, or that fdash could not draw. */
export function EndedScreen(props: { readonly phase: Ended; readonly client: ScreenClient | undefined }) {
  const { t } = useTranslation();
  return (
    <div className="grid content-start justify-items-start gap-3 p-4">
      <StatusMessage tone="error" text={t("screens.ended")} detail={props.phase.error?.message ?? ""} />
      <div className="flex flex-wrap gap-2">
        <EndedButtons {...props} isAlone />
      </div>
    </div>
  );
}
