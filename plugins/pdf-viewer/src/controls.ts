/** The header's buttons and statuses, and the keys of the page. */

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

/** To be called before the view is restored, which then shows where it is. */
export function bindControls(view: PdfView, controls: Controls): void {
  const { previous, next, zoomOut, fit, zoomIn } = controls;
  previous.addEventListener("click", () => view.step(-1));
  next.addEventListener("click", () => view.step(1));
  zoomOut.addEventListener("click", () => view.zoomStep("out"));
  zoomIn.addEventListener("click", () => view.zoomStep("in"));
  fit.addEventListener("click", () => view.zoomTo(FIT_WIDTH));
  view.onChanged = () => {
    controls.position.textContent = `Page ${String(view.current + 1)} of ${String(view.count)}`;
    previous.disabled = view.current <= 0;
    next.disabled = view.current >= view.count - 1;
    const scale = percent(view.scale);
    controls.zoom.textContent = view.zoom.kind === "width" ? `Fit · ${scale}` : scale;
  };
  const keys: Readonly<Record<string, () => void>> = {
    ArrowLeft: () => view.step(-1),
    ArrowRight: () => view.step(1),
    Home: () => view.goTo(0),
    End: () => view.goTo(view.count - 1),
    "+": () => view.zoomStep("in"),
    "=": () => view.zoomStep("in"),
    "-": () => view.zoomStep("out"),
    "0": () => view.zoomTo(FIT_WIDTH),
  };
  window.addEventListener("keydown", (event) => {
    if (event.ctrlKey || event.altKey || event.metaKey || event.target instanceof HTMLInputElement) return;
    // With Shift they change the selection.
    if (event.shiftKey && /^(?:Arrow|Home|End)/.test(event.key)) return;
    const action = keys[event.key];
    if (action === undefined) return;
    event.preventDefault();
    action();
  });
}
