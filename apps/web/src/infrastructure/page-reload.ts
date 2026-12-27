let isWantedAnyway = false;

// Added as the app loads, before anything can hold the page: Chromium calls the listeners of this event in the order in which they
// were added, also those for the capture phase.
window.addEventListener("beforeunload", (event) => {
  if (isWantedAnyway) event.stopImmediatePropagation();
  isWantedAnyway = false;
});

/** Loads the page again. The browser asks first while the page has an unsent text; the desktop app then stays without a word. */
export function reloadPage(): void {
  window.location.reload();
}

/**
 * Loads the page again although it has an unsent text: the user was told, and chose it. Nobody who holds the page hears that it is
 * about to go; it still says its last words when it goes (`pagehide`).
 */
export function reloadPageAnyway(): void {
  isWantedAnyway = true;
  window.location.reload();
}
