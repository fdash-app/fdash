/** What draws a text and its logic: loaded with the first text, so whoever opens none does not wait for it. */
export { openText } from "../../features/text-viewer/open-texts.ts";
export { OwnTextSource } from "../../infrastructure/text-logic/own-text-source.ts";
export { TextLogic } from "../../infrastructure/text-logic/text-logic.ts";
export { screenRights, TextSource, viewerRights } from "../../infrastructure/text-logic/text-source.ts";
export { TextBody } from "./text-body.tsx";
export { TextScroller } from "./text-scroller.tsx";
