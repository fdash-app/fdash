/** English strings of the list of unsaved changes, merged into the app's dictionary while the module runs. */
export const UNSAVED_STRINGS = {
  commands: { changes: { unsaved: "Unsaved changes" } },
  unsavedList: {
    title: "Unsaved changes",
    list: "Files with unsaved changes",
    none: "Nothing is unsaved.",
    open: "Open",
    openFile: "Open {{name}}",
    discard: "Discard",
    discardFile: "Discard the changes of {{name}}",
    close: "Close",
    cancel: "Cancel",
    confirmTitle: "Discard the changes of {{name}}?",
    confirm: "Discard changes",
    keptOnDisk: "The file stays as it was saved last. What was typed since cannot be brought back.",
    inUse: "It is open now, here or in another window. What was typed there is lost too.",
    typedSince: "{{name}} was typed in meanwhile, so nothing was discarded.",
    failed: "The changes could not be discarded: {{reason}}",
  },
} as const;
