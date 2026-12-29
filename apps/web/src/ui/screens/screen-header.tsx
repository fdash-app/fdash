import type { ScreenElementOf } from "@fdash-app/contracts";
import { type Drawn, useDrawing } from "./drawing.ts";
import { Bar, partsOf } from "./screen-bar.tsx";
import { ROW_OF_CONTROLS } from "./screen-blocks.tsx";

/** Marks the bar of a screen in the header of its tab: who is on one of its controls is in the screen. */
export const HEADER_OF_TAB = "data-header-of-tab";

/** The header of the tab as the plugin arranges it. What is wrong in it stands in the screen, as the header has one line. */
export function ScreenHeader({
  element,
  inert,
}: Drawn<ScreenElementOf<"bar">> & { readonly inert: boolean }) {
  const { tabId, view } = useDrawing();
  return (
    <div className="contents" inert={inert} {...{ [HEADER_OF_TAB]: tabId, [ROW_OF_CONTROLS]: "" }}>
      <Bar
        parts={partsOf(element, view.screen)}
        place="header"
        tone={element.tone}
        {...(element.label === undefined ? {} : { label: element.label })}
      />
    </div>
  );
}
