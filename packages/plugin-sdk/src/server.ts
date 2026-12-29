/**
 * Server entry of the plugin SDK (runs in a plugin host process, in a job worker for tasks and in a
 * plugin sandbox for VFS providers and operations). The runtime interface plugins program against
 * is generated from the WIT in `@fdash-app/contracts` (ADR-0023) and re-exported here as types; nothing
 * in it is Node-specific (`tooling/architecture/src/plugin-sdk-neutral.test.ts`).
 */

export type {
  PluginAbortSignal,
  PluginManifest,
  PluginModule,
  PluginRuntimeServices,
} from "@fdash-app/contracts";
export {
  missingCapabilities,
  PLUGIN_CAPABILITIES,
  type PluginCapability,
} from "@fdash-app/contracts";
export {
  actions,
  type CallContext,
  type CallKv,
  type ColumnHandler,
  type CommandHandler,
  definePlugin,
  type PluginDefinition,
  type TaskAnswer,
  type TaskContext,
  type TaskFiles,
  type TaskHandler,
} from "./define-plugin.ts";
export { editedFile, expectedFile, filePart, newPiece } from "./file-edit.ts";
export type * from "./generated/runtime-types.ts";
export type { FileReader, GivenFile, OpenFile } from "./open-file.ts";
export type { OperationContext, OperationHandler, OperationOutputs } from "./operation-support.ts";
export { errorCodeOf, pluginError } from "./plugin-error.ts";
export type { RenditionAsk, RenditionHandler, RenditionImage } from "./rendition-support.ts";
export type { SubmittedPlan } from "./submitted-plan.ts";
export type { TaskHttp, TaskHttpRequest, TaskHttpResponse } from "./task-http.ts";
export { type NumberedLine, type OwnText, openText, type Text } from "./text.ts";
export type { TextEncoding } from "./text-scans.ts";
export { PLUGIN_API_STABILITY, PLUGIN_API_VERSION } from "./version.ts";
export type { MountedFolder, VfsProviderDefinition } from "./vfs-support.ts";
