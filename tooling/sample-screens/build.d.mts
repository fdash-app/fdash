/** Builds the plugin of the described screens into `folder`; `when` says where the menu offers its commands. */
export function buildScreensPlugin(folder: string, when?: string): Promise<void>;
/** The viewers "Facts" of the samples in Rust as a plugin of its own; their component is built before. */
export function buildRustViewerPlugin(folder: string): Promise<void>;
