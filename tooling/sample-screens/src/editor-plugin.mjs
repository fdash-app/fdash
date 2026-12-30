import { definePlugin } from "@fdash-app/plugin-sdk/server";
import { draft } from "./editor.ts";

/** A plugin that is nothing but an editor of `.lines` files. */
const plugin = definePlugin({ screens: { "sample-editor.draft": draft } });

export { plugin as default };
