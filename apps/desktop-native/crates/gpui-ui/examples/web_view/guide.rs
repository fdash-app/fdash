//! What to look at in the trial, shown beside the page.

/// What to do, and what should be seen then.
pub const STEPS: [(&str, &str); 9] = [
    (
        "1  a PDF (2 a text, 0 closes)",
        "Does it come without a flash? Scroll with the wheel.",
    ),
    (
        "M  a menu over the page",
        "All of it is seen; with a soft edge, or a hard one where a hole is cut (Windows without --below). A click counts for the menu. Escape closes it.",
    ),
    (
        "T, D  a tooltip, a dialog",
        "Does the page jump or blink when they come and go?",
    ),
    (
        "Drag the splitter, resize the window",
        "Does the page follow, or lag and flicker?",
    ),
    (
        "Move the window to the other monitor",
        "Is the page sharp and in its place at another scale?",
    ),
    (
        "Tab into the page, Tab on, Shift+Tab",
        "The blue frame says that the page has the keys. Do they come back at both ends?",
    ),
    (
        "Escape, F6, F10, Alt inside the page",
        "Each is told in the list below, and the app has the keys again.",
    ),
    (
        "L  light and dark",
        "Does the page follow at once? Press 0, then 1: is there a white flash in the dark?",
    ),
    (
        "W  the wrong way, for comparison",
        "A menu without a hole: the page hides it on Windows without --below.",
    ),
];
