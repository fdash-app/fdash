import type { ScreenElementOf } from "@fdash-app/contracts";
import { Button, Modal } from "@fdash-app/ui-kit";
import { blocksOf } from "@fdash-app/web-core";
import { type ReactNode, useState } from "react";
import { useTranslation } from "react-i18next";
import { type Drawn, useDrawing } from "./drawing.ts";
import { PluginName, WordsInDialog } from "./screen-buttons.tsx";
import { Blocks, PartOf } from "./screen-parts.tsx";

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
