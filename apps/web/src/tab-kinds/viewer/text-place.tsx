import { type Ref, useEffect, useState } from "react";
import { useTranslation } from "react-i18next";
import { PagePlaceholder } from "../page-view.tsx";

/** Most texts are there before this; a word that comes and goes at once would only flicker. */
const SAID_AFTER_MS = 400;

export interface TextPlaceProps {
  readonly name: string;
  readonly ref: Ref<HTMLDivElement>;
}

/** The place of a text that is on its way: it takes the focus, and says after a moment that there is something to wait for. */
export function TextPlace({ name, ref }: TextPlaceProps) {
  const { t } = useTranslation();
  const [isLong, setLong] = useState(false);
  useEffect(() => {
    const timer = setTimeout(() => setLong(true), SAID_AFTER_MS);
    return () => clearTimeout(timer);
  }, []);
  return (
    // biome-ignore lint/a11y/useSemanticElements: a fieldset groups form controls; this stands for the text.
    <div
      ref={ref}
      role="group"
      aria-label={name}
      aria-busy="true"
      tabIndex={-1}
      className="grid min-h-0 w-full flex-1 place-content-center outline-none"
    >
      {isLong ? <PagePlaceholder name={name} icon="file" /> : null}
      <p role="status" className="sr-only">
        {isLong ? t("panel.loading") : null}
      </p>
    </div>
  );
}
