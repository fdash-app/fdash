import {
  type FramePage,
  openViewer,
  pageElement,
  showShortcut,
  viewerChrome,
} from "@fdash-app/plugin-sdk/web";
import { attachGestures } from "./gestures.ts";
import { imageSteps } from "./image-steps.ts";
import { RenditionStore } from "./rendition-store.ts";
import { sizeSettings } from "./sources.ts";
import { ImageViewer, type ViewerElements } from "./viewer.ts";
import { FIT, pinchZoom } from "./zoom.ts";

/**
 * The image viewer's page (brief 8.7): shows the image fdash opened it on, fitted to the window
 * or zoomed, and steps through the folder's other images. A placeholder shows at once, then a
 * rendition sized to the screen, the original only when zoom needs it (ADR-0034, viewer use).
 * fdash's keys (Escape, F3) and theme reach it through the SDK, as does the page shell (header,
 * status, note, Retry, focus).
 */

const element = <T extends HTMLElement>(id: string) => pageElement<T>(document, id);
const position = element<HTMLParagraphElement>("position");
const chrome = viewerChrome({
  status: position,
  notice: element<HTMLParagraphElement>("notice"),
  retry: element<HTMLButtonElement>("retry"),
});
const elements: ViewerElements = {
  stage: element("stage"),
  picture: element("picture"),
  image: element("image"),
  placeholder: element("placeholder"),
  position,
  zoomStatus: element("zoom"),
  previous: element<HTMLButtonElement>("previous"),
  next: element<HTMLButtonElement>("next"),
};
const buttons = {
  previous: elements.previous,
  next: elements.next,
  zoomOut: element<HTMLButtonElement>("zoom-out"),
  fit: element<HTMLButtonElement>("fit"),
  actual: element<HTMLButtonElement>("actual"),
  zoomIn: element<HTMLButtonElement>("zoom-in"),
};

/** What the buttons do, and the shortcuts of the same names, whose keys are in the settings of fdash. */
function bindActions(viewer: ImageViewer, page: FramePage): void {
  const actions = {
    previous: () => void viewer.step(-1),
    next: () => void viewer.step(1),
    zoomOut: () => viewer.zoomStep("out"),
    zoomIn: () => viewer.zoomStep("in"),
    fit: () => viewer.zoomTo(FIT),
    actual: () => viewer.zoomTo({ kind: "scale", scale: 1 }),
  };
  for (const name of ["previous", "next", "zoomOut", "zoomIn", "fit", "actual"] as const) {
    const button = buttons[name];
    button.addEventListener("click", actions[name]);
    page.onShortcut(name, actions[name]);
    showShortcut(page, button, name);
  }
  page.onShortcut("first", () => void viewer.step("first"));
  page.onShortcut("last", () => void viewer.step("last"));
  chrome.onRetry(() => void viewer.show());
  // A double click switches between fitted and the image's own size.
  elements.stage.addEventListener("dblclick", () => (viewer.fitted ? actions.actual() : actions.fit()));
}

/** Keys that mean what the picture allows: Space goes on where no button has it, and arrows scroll a zoomed picture. */
function bindOwnKeys(viewer: ImageViewer): void {
  window.addEventListener("keydown", (event) => {
    if (event.ctrlKey || event.altKey || event.metaKey) return;
    const isStep = event.key === " " ? !(event.target instanceof HTMLButtonElement) : viewer.fits;
    const step = ({ ArrowLeft: -1, ArrowRight: 1, " ": 1 } as const)[event.key];
    if (step === undefined || !isStep) return;
    event.preventDefault();
    void viewer.step(step);
  });
}

/** Renditions are read as bytes (cancellable) and drawn from object URLs. */
const store = new RenditionStore({
  fetch: async (url, signal) => {
    const response = await fetch(url, { credentials: "omit", signal });
    if (!response.ok) throw new Error(`The rendition answered ${String(response.status)}`);
    return response.blob();
  },
  createObjectUrl: (blob) => URL.createObjectURL(blob),
  revokeObjectUrl: (url) => URL.revokeObjectURL(url),
});

async function start(): Promise<void> {
  const { stage } = elements;
  const opened = await openViewer(window, { region: stage, chrome, noFile: "No image to show." });
  if (opened === undefined) return;
  const settings = sizeSettings(await opened.page.settings(), opened.page.device);
  const steps = imageSteps(opened.page);
  const viewer = new ImageViewer(opened.page, opened.file, { elements, chrome }, store, settings, steps);
  opened.page.onContext(({ settings: now, device }) => {
    if (now !== undefined) viewer.setSizes(sizeSettings(now, device));
  });
  bindActions(viewer, opened.page);
  bindOwnKeys(viewer);
  attachGestures(stage, {
    pannable: () => !viewer.fits,
    pan: (dx, dy) => {
      stage.scrollLeft -= dx;
      stage.scrollTop -= dy;
    },
    swipe: (direction) => void viewer.step(direction),
    pinchStart: () => viewer.scale,
    pinch: (startScale, ratio) => viewer.zoomTo(pinchZoom(startScale, ratio)),
  });
  new ResizeObserver(() => viewer.layout()).observe(stage);
  window.addEventListener("pagehide", () => store.clear());
  opened.page.onNeighboursChanged(() => void viewer.lookAround());
  await viewer.show();
  await viewer.lookAround();
}

void start();
