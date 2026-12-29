import type { ScreenElement } from "@fdash-app/contracts";
import type { MenuItem } from "@fdash-app/ui-kit";
import { openExternalPage } from "../../infrastructure/external-page.ts";
import { iconOf } from "./button-icon.ts";
import { buttonInMenu } from "./button-in-menu.ts";
import { type Drawing, useDrawing } from "./drawing.ts";

/** Parts of a menu as what stands behind its dots, and what is done when one of them is chosen. */
export function usePartsInMenu() {
  const drawing = useDrawing();
  const does = new Map<string, () => void>();
  return {
    inMenu: (part: ScreenElement) => itemOf(part, drawing, does),
    choose: (id: string) => does.get(id)?.(),
  };
}

/** What stands for a part there; nothing for one that no menu can hold. `does`: what the items do, by their ids. */
function itemOf(
  part: ScreenElement,
  drawing: Drawing,
  does: Map<string, () => void>,
): Omit<MenuItem, "id"> | undefined {
  const { view, press, typing, keysOf } = drawing;
  const keysIn = (name: string | undefined) => {
    const [shortcut] = keysOf(name);
    return shortcut === undefined ? {} : { shortcut };
  };
  if (part.type === "button") {
    const { id } = part;
    does.set(id, () => press({ id, button: part }));
    return buttonInMenu(part, drawing);
  }
  if (part.type === "checkbox") {
    const checked = view.drafts.get(part.id)?.value ?? part.value;
    does.set(part.id, () => typing()?.change(part.id, checked !== true));
    return {
      label: part.label,
      ...(part.icon === undefined ? {} : { icon: iconOf(part.icon) }),
      checked: checked === true,
      disabled: part.disabled === true,
      ...keysIn(part.shortcut),
    };
  }
  if (part.type === "link") {
    does.set(part.id, () => openExternalPage(part.url));
    return { label: part.label, ...keysIn(part.shortcut) };
  }
  if (part.type === "select" || part.type === "filter") {
    const chosen = view.drafts.get(part.id)?.value ?? part.value;
    const isOff = part.disabled === true;
    const children = part.options.map(({ key, label }) => {
      const id = JSON.stringify([part.id, key]);
      does.set(id, () => typing()?.change(part.id, key));
      return { id, label, checked: key === chosen, oneOfSeveral: true, disabled: isOff };
    });
    const value = part.options.find(({ key }) => key === chosen)?.label;
    return {
      label: part.label,
      children,
      ...(value === undefined ? {} : { value }),
      ...keysIn(part.shortcut),
    };
  }
  return undefined;
}
