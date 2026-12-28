import type { SignalWindow } from "../infrastructure/window-signals.ts";

/** A window whose focus, visibility and network the test sets, with its events. */
export function fakeSignalWindow(start: { focused?: boolean; visibility?: DocumentVisibilityState } = {}) {
  const target = new EventTarget();
  const page = Object.assign(new EventTarget(), {
    focused: start.focused ?? true,
    visibilityState: start.visibility ?? "visible",
    hasFocus: () => page.focused,
  });
  const view = Object.assign(target, { document: page }) as unknown as SignalWindow;
  return {
    view,
    send(type: "blur" | "focus", focused: boolean) {
      page.focused = focused;
      target.dispatchEvent(new Event(type));
    },
    show(visibility: DocumentVisibilityState) {
      page.visibilityState = visibility;
      page.dispatchEvent(new Event("visibilitychange"));
    },
    online() {
      target.dispatchEvent(new Event("online"));
    },
  };
}
