/** The viewer of the built-in plugin of the same name; no installed plugin can take the id of a built-in one. */
const TEXT_VIEWER = "text-viewer.text";

/** Whether fdash draws this viewer itself (ADR-0058) instead of loading a page of its plugin. */
export const isTextViewer = (viewerId: string): boolean => viewerId === TEXT_VIEWER;
