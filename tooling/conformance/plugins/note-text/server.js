// Renditions of `.notetext` files: the "image" is the encoding that fdash found and the text it decoded.

// biome-ignore lint/style/noDefaultExport: the plugin host loads the default export.
export default {
  create(host) {
    return {
      lifecycle: {
        hello: () => ({ apiVersion: "0.7.2", requires: ["renditions"], uses: [] }),
        activate: () => undefined,
        deactivate: () => undefined,
      },
      renditions: {
        async render(call, { source }) {
          const { encoding, utf8 } = await host.files.readText(call.id, { tag: "given", val: source });
          const chunks = [];
          for (;;) {
            const chunk = await host.bytes.read(utf8, 65_536);
            if (chunk.length === 0) break;
            chunks.push(chunk);
          }
          const text = Buffer.concat(chunks).toString("utf8");
          const stream = await host.bytes.open(call.id);
          const image = new TextEncoder().encode(`${encoding}: ${text}`);
          // The core takes the bytes only once it has the stream.
          void host.bytes.write(stream, image).then(() => host.bytes.finish(stream));
          return {
            format: "png",
            width: 1,
            height: 1,
            placeholder: { format: "test", value: encoding },
            bytes: stream,
          };
        },
      },
    };
  },
};
