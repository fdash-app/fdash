import type { ScreenElementOf } from "@fdash-app/contracts";
import { ariaKeys, Button, cn, ExternalLink, Icon, Modal } from "@fdash-app/ui-kit";
import { elementOf } from "@fdash-app/web-core";
import type { ReactNode } from "react";
import { useTranslation } from "react-i18next";
import { type Drawn, needsPlugin, type Press, useDrawing } from "./drawing.ts";
import { PartMark } from "./focus-keeper.tsx";

/** Buttons at a title or at the end of a footer. */
export function ScreenButtons({ ids }: { readonly ids: readonly string[] }) {
  const { view } = useDrawing();
  return ids
    .flatMap((id) => elementOf(view.screen, id, "button") ?? [])
    .map((element) => (
      <PartMark key={element.id} id={element.id}>
        <ScreenButton element={element} />
      </PartMark>
    ));
}

export function ScreenButton({
  element,
  isBare = false,
  size = "md",
}: Drawn<ScreenElementOf<"button">> & {
  /** Whoever draws the bar around it says why its press failed. */
  readonly isBare?: boolean;
  readonly size?: "md" | "line";
}) {
  const { t } = useTranslation();
  const { front, press, keysOf, isAway, heldKey } = useDrawing();
  const { id, label, name, style, busy, disabled, error } = element;
  const keys = keysOf(element.shortcut);
  const isLine = size === "line";
  const variant = isLine
    ? "ghost"
    : style === "danger"
      ? "danger"
      : id === front.primary
        ? "primary"
        : "default";
  return (
    <span className={cn("inline-grid max-w-full min-w-0 gap-1", !isLine && "content-start")}>
      <Button
        variant={variant}
        size={size}
        disabled={disabled === true}
        // One at work keeps the focus, so it is not `disabled`.
        {...(busy === true ? { "aria-disabled": true, "aria-busy": true } : {})}
        resting={isAway && busy !== true && needsPlugin(element)}
        {...(name === undefined ? {} : { "aria-label": name, title: name })}
        aria-keyshortcuts={ariaKeys(keys)}
        {...(keys[0] === undefined ? {} : { title: `${name ?? label} (${keys[0]})` })}
        onClick={() => {
          if (busy !== true) press({ id, button: element });
        }}
        onKeyDown={(event) => {
          if (event.key !== "Enter" || event.ctrlKey || event.altKey || event.metaKey) return;
          const what = `Enter on ${id}`;
          if (!event.repeat) {
            heldKey.begin(what);
            return;
          }
          // The browser would press it again itself.
          event.preventDefault();
          if (busy !== true && heldKey.isFor(what)) press({ id, button: element, held: true });
        }}
        className="max-w-full justify-self-start"
      >
        {busy === true ? (
          <Icon
            name="refresh"
            className="size-(--fd-inline-icon-size) animate-spin motion-reduce:animate-none"
          />
        ) : null}
        <span className="truncate">{label}</span>
      </Button>
      {error === undefined || isBare ? null : (
        <span role="alert" className="max-w-(--fd-prose-width) text-meta wrap-anywhere text-danger">
          {t("screens.pressFailed", { message: error })}
        </span>
      )}
    </span>
  );
}

export const ScreenLink = ({
  element,
  isSmall = false,
}: Drawn<ScreenElementOf<"link">> & { readonly isSmall?: boolean }) => (
  <span className={cn("inline-flex items-center", !isSmall && "min-h-control")}>
    <ExternalLink href={element.url} text={element.label} />
  </span>
);

/** The question before a press that wants one. */
export function ConfirmPress(props: {
  readonly press: Press;
  readonly onConfirm: () => void;
  readonly onClose: () => void;
}) {
  const { t } = useTranslation();
  const { isAway } = useDrawing();
  const { button } = props.press;
  return (
    <Modal
      title={button.name ?? button.label}
      role="alertdialog"
      onClose={props.onClose}
      actions={
        <>
          <Button onClick={props.onClose}>{t("screens.cancel")}</Button>
          <Button
            variant={button.style === "danger" ? "danger" : "primary"}
            resting={isAway}
            onClick={props.onConfirm}
          >
            {button.label}
          </Button>
        </>
      }
    >
      <p className="m-0 whitespace-pre-line wrap-anywhere">{button.confirm}</p>
      <PluginName />
      <WordsInDialog />
    </Modal>
  );
}

/** At the end of a dialog, in view however long the dialog is. `children`: what else fdash has to say there. */
export function WordsInDialog({ children = null }: { readonly children?: ReactNode }) {
  const { words } = useDrawing();
  if (words === null && children === null) return null;
  return (
    <div className="sticky bottom-0">
      {children}
      {words}
    </div>
  );
}

/** Marks a dialog with the tab whose screen it belongs to: who is in the one is in the other. */
export const DIALOG_OF_TAB = "data-dialog-of-tab";

/** Stands in every dialog of a plugin, so that none looks like one of fdash itself. */
export function PluginName() {
  const { t } = useTranslation();
  const { tabId, plugin } = useDrawing();
  return (
    <p className="m-0 text-meta text-muted-fg" {...{ [DIALOG_OF_TAB]: tabId }}>
      {t("screens.dialogOf", { plugin })}
    </p>
  );
}
