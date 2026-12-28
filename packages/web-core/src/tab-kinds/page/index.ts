/** The tab kind `page`: a page of a plugin's own, opened by its command. */
export { PAGE_HEADER_COMMANDS } from "./header-commands.ts";
export { type PageData, type PageFile, pageData, type TextPlace } from "./page-kind.ts";
export {
  handFiles,
  keepTextPlace,
  type OpenPageContext,
  openPage,
  savePageState,
  textPlaceIn,
} from "./page-tabs.ts";
