import { definePlugin } from "@fdash-app/plugin-sdk/server";
import { SCREENS } from "./screens.ts";
import { TASKS } from "./tasks.ts";

/** The samples of the SDK as a plugin that works, with tasks that only pretend. */
const plugin = definePlugin({ screens: SCREENS, tasks: TASKS });

export { plugin as default };
