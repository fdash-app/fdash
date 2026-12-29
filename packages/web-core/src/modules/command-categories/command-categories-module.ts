import type { CoreModule } from "../core-module.ts";
import { categoryGroups } from "./command-category.ts";

/** Command categories: commands that name a category are grouped in its submenu. */
export const COMMAND_CATEGORIES_MODULE: CoreModule = {
  id: "command-categories",
  commandGroups: categoryGroups,
};
