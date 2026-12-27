/** The header's buttons and statuses, and the shortcuts of the page. */

import { type FramePage, showShortcut } from "@fdash-app/plugin-sdk/web";
import { FIT_WIDTH, percent } from "./layout.ts";
import type { PdfView } from "./pdf-view.ts";

export interface Controls {
  readonly previous: HTMLButtonElement;
  readonly next: HTMLButtonElement;
  readonly zoomOut: HTMLButtonElement;
  readonly fit: HTMLButtonElement;
  readonly zoomIn: HTMLButtonElement;
  /** Says which page is in view. */
  readonly position: HTMLElement;
  readonly zoom: HTMLElement;
}

/** The keys that the settings of fdash give the buttons. */
export function showKeys(page: FramePage, controls: Controls): void {
  for (const name of ["previous", "next", "zoomOut", "fit", "zoomIn"] as const)
    showShortcut(page, controls[name], name);
}

/** To be called before the view is restored, which then shows where it is. */
export function bindControls(view: PdfView, controls: Controls, page: FramePage): void {
  const { previous, next } = controls;
  const actions = {
    previous: () => view.step(-1),
    next: () => view.step(1),
    zoomOut: () => view.zoomStep("out"),
    zoomIn: () => view.zoomStep("in"),
    fit: () => view.zoomTo(FIT_WIDTH),
  };
  for (const name of ["previous", "next", "zoomOut", "zoomIn", "fit"] as const) {
    controls[name].addEventListener("click", actions[name]);
    page.onShortcut(name, actions[name]);
  }
  page.onShortcut("first", () => view.goTo(0));
  page.onShortcut("last", () => view.goTo(view.count - 1));
  view.onChanged = () => {
    controls.position.textContent = `Page ${String(view.current + 1)} of ${String(view.count)}`;
    previous.disabled = view.current <= 0;
    next.disabled = view.current >= view.count - 1;
    const scale = percent(view.scale);
    controls.zoom.textContent = view.zoom.kind === "width" ? `Fit · ${scale}` : scale;
  };
}
