import type { ScreenElementOf } from "@fdash-app/contracts";
import { Button, cn, Modal } from "@fdash-app/ui-kit";
import { blocksOf, footerParts } from "@fdash-app/web-core";
import { type ReactNode, useState } from "react";
import { useTranslation } from "react-i18next";
import { type Drawn, useDrawing } from "./drawing.ts";
import { PluginName, ScreenButtons, WordsInDialog } from "./screen-buttons.tsx";
import { Blocks, PartOf } from "./screen-parts.tsx";

/** The bar at the end of the screen: texts below each other at its start, buttons at its end. */
export function ScreenFooter({ element }: Drawn<ScreenElementOf<"footer">>) {
  const { view, width } = useDrawing();
  const { texts, buttons, isNarrow } = footerParts(view.screen, element.id, width);
  return (
    <footer className="flex min-w-0 shrink-0 flex-wrap items-center gap-x-4 gap-y-2 border-t border-border bg-surface px-3 py-2">
      {texts.length === 0 ? null : (
        <div className="grid min-w-0 grow-9999 basis-(--fd-field-min-width) gap-1">
          <Blocks blocks={blocksOf(view.screen, texts, "flow")} />
        </div>
      )}
      {buttons.length === 0 ? null : (
        <div
          className={cn(
            "ml-auto flex max-w-full flex-wrap justify-end gap-2",
            // Those that get a line of their own fill it.
            isNarrow && "grow *:grow *:*:justify-self-stretch",
          )}
        >
          <ScreenButtons ids={buttons} />
        </div>
      )}
    </footer>
  );
}

/** A dialog of the screen; the buttons at its end are its actions. `told`: what fdash says, which the dialog would cover elsewhere. */
export function ScreenDialog({
  element,
  told,
}: Drawn<ScreenElementOf<"dialog">> & { readonly told: ReactNode }) {
  const { t } = useTranslation();
  const { view, dismiss } = useDrawing();
  const [isUnasked] = useState(view.unasked.has(element.id));
  const blocks = blocksOf(view.screen, element.children, "flow");
  const last = blocks.at(-1);
  const actions = last?.kind === "buttons" ? last.ids : [];
  const close = () => dismiss(element.id);
  return (
    <Modal
      title={element.title}
      onClose={close}
      unasked={isUnasked}
      actions={
        actions.length === 0 ? (
          <Button onClick={close}>{t("screens.close")}</Button>
        ) : (
          actions.map((id) => <PartOf key={id} id={id} />)
        )
      }
    >
      <Blocks blocks={actions.length === 0 ? blocks : blocks.slice(0, -1)} />
      <PluginName />
      <WordsInDialog>{told}</WordsInDialog>
    </Modal>
  );
}
