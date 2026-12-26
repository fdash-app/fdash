// The page does everything; the plugin only says hello.

// biome-ignore lint/style/noDefaultExport: the plugin host loads the default export.
export default {
  create: () => ({
    lifecycle: {
      hello: () => ({ apiVersion: "0.6.0", requires: [], uses: [] }),
      activate: () => undefined,
      deactivate: () => undefined,
    },
  }),
};
