/** The tab kind `viewer`: a file in a plugin's viewer page. */
export {
  canShowTab,
  DETACHED_VIEWER_COMMANDS,
  showTab,
  VIEWER_SWITCH_COMMAND,
  type ViewerChoiceContext,
} from "./commands.ts";
export { OpenedByName, type ToldByContent } from "./open-by-name.ts";
export { RightViewers, rightViewer } from "./right-viewer.ts";
export { isSureTab, type ViewerData, viewedName, viewerData } from "./viewer-kind.ts";
export { followShownFile, leaveViewer, openViewer, saveViewState, switchViewer } from "./viewer-tabs.ts";
