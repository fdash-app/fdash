import type { ScreenElement, ScreenElementOf } from "@fdash-app/contracts";
import { FittedMenu, type FittedMenuItem } from "@fdash-app/ui-kit";
import { fitting } from "@fdash-app/web-core";
import { useTranslation } from "react-i18next";
import { type Drawn, useDrawing } from "./drawing.ts";
import { PartMark } from "./focus-keeper.tsx";
import { usePartsInMenu } from "./part-in-menu.ts";
import { ScreenButton, ScreenLink } from "./screen-buttons.tsx";
import { ScreenFilter, ScreenSelect, ScreenSwitch } from "./screen-fields.tsx";

/** The menu of a plugin, wherever it stands: actions in one line, and those that are not seen behind its dots. */
export function ScreenMenu({ element: { label, children } }: Drawn<ScreenElementOf<"menu">>) {
  const { t } = useTranslation();
  const { view, typing } = useDrawing();
  const { screen } = view;
  const { inMenu, choose } = usePartsInMenu();
  const items: FittedMenuItem[] = [];
  let group = 0;
  // The line between two groups shows only where both are behind the dots, which only the menu knows.
  for (const id of children) {
    const part = screen.elements.get(id);
    if (part?.type === "separator") group += 1;
    const menu = part === undefined ? undefined : inMenu(part);
    if (part === undefined || menu === undefined) continue;
    const show = "show" in part ? part.show : undefined;
    items.push({
      id,
      group,
      content: (
        <PartMark id={id}>
          <Action element={part} />
        </PartMark>
      ),
      menu,
      ...(show === undefined ? {} : { show }),
    });
  }
  return (
    <FittedMenu
      {...(label === undefined ? {} : { label })}
      moreLabel={t("screens.more")}
      items={items}
      fits={fitting}
      onMenuSelect={choose}
      takesFocus={(id) => typing()?.askedFocus.take(id) === true}
    />
  );
}

/** One that is seen: its icon alone where it has one. */
function Action({ element }: { readonly element: ScreenElement }) {
  if (element.type === "button")
    return <ScreenButton element={element} isBare size={element.icon === undefined ? "md" : "icon"} />;
  if (element.type === "checkbox") return <ScreenSwitch element={element} isInMenu />;
  if (element.type === "select") return <ScreenSelect element={element} isBare />;
  if (element.type === "filter") return <ScreenFilter element={element} />;
  if (element.type === "link") return <ScreenLink element={element} />;
  return null;
}
